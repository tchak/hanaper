#!/usr/bin/env node
// Keeps the files of `lang/` up to date with the texts of the server, as `lingui extract` does those
// of the frontend. A text is empty in `en-GB.json`, whose language it is written in, and in the file
// of another language until it is translated. With `--check`, it only tells whether they are, and translated.

import { globSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';

// The paths below are those of the repository, wherever this is run from.
process.chdir(path.join(import.meta.dirname, '..'));

const SOURCE = 'lang/en-GB.json';

// An escape is matched over a line break too, for `unescaped` to refuse a text that goes on after one.
const STRING = String.raw`"((?:[^"\\]|\\[\s\S])*)"`;
const RAW_STRING = String.raw`r#*"`;

/** Where the texts are, each followed by what comes before it. The plural stands for both its forms. */
const TEXTS = {
  'src/**/*.rs': [
    String.raw`lang::get!\(\s*`,
    String.raw`\.text\(\s*`,
    String.raw`\.(?:message|reject)\(\s*`,
    String.raw`\bMessage::new\(\s*`,
    String.raw`\blabel = `,
    String.raw`\bsubject = `,
  ],
  'resources/views/**/*.html': [String.raw`\b__\(\s*`],
};
const PLURALS = {
  'src/**/*.rs': [String.raw`lang::choice!\([^"]*?${STRING},\s*`, String.raw`\.counted\([^"]*?${STRING},\s*`],
  'resources/views/**/*.html': [String.raw`\btrans_choice\([^"]*?${STRING},\s*`],
};

const texts = find(TEXTS).union(fieldNames());
const plurals = find(PLURALS);
// What the application said before this run: among these, what it no longer says goes from every file.
const dropped = Object.keys(JSON.parse(read(SOURCE) ?? '{}')).filter((text) => !texts.has(text) && !plurals.has(text));
const isCheck = process.argv.includes('--check');
const stale = [SOURCE, ...globSync('lang/*.json').filter((file) => file !== SOURCE)].filter(update);

if (isCheck && stale.length > 0) {
  console.error(`${stale.join(', ')} is out of date: run \`npm run i18n:extract\`.`);
  process.exit(1);
}

if (isCheck) {
  const wrong = globSync('lang/*.json')
    .filter((file) => file !== SOURCE)
    .flatMap(mistakes);

  if (wrong.length > 0) {
    console.error(wrong.join('\n'));
    process.exit(1);
  }
}

console.log(`${texts.size + plurals.size} texts of the server, in ${isCheck ? 'every file' : 'the files'} of lang/.`);

/** Adds to a file the texts it lacks, and returns whether it had to change. */
function update(file) {
  const before = read(file);
  const translations = before === null ? {} : JSON.parse(before);
  // The forms a language needs are those its file has already, once one is translated.
  const forms = Object.values(translations).find((value) => typeof value === 'object') ?? { one: '', other: '' };
  const entries = new Map(Object.entries(translations));

  // The others also translate what the framework says, which isn't known here: they only lose what
  // the application is known to have said.
  for (const text of dropped) entries.delete(text);
  for (const text of texts) if (!entries.has(text)) entries.set(text, '');
  for (const text of plurals) {
    if (!entries.has(text)) entries.set(text, Object.fromEntries(Object.keys(forms).map((form) => [form, ''])));
  }

  const after = `${JSON.stringify(Object.fromEntries([...entries].sort(byText)), null, 4)}\n`;
  if (after === before) return false;

  if (!isCheck) {
    mkdirSync('lang', { recursive: true });
    writeFileSync(file, after);
  }

  return true;
}

/** The texts a file leaves untranslated, or translates without all that the text is given. */
function mistakes(file) {
  return Object.entries(JSON.parse(read(file))).flatMap(([text, translation]) =>
    (typeof translation === 'object' ? Object.values(translation) : [translation]).flatMap((form) => {
      if (form === '') return `${file}: "${text}" isn't translated.`;

      return placeholders(form) === placeholders(text)
        ? []
        : `${file}: "${text}" has other placeholders than "${form}".`;
    }),
  );
}

function placeholders(text) {
  return [...new Set(text.match(/(?<![\w:]):[a-z_]+|\{\w+\}/g))].sort((a, b) => a.localeCompare(b)).join();
}

function find(places) {
  const found = new Set();

  for (const [files, calls] of Object.entries(places)) {
    const sources = globSync(files);
    if (sources.length === 0) fail(`no file matches ${files}.`);

    for (const file of sources) {
      const source = withoutComments(readFileSync(file, 'utf8'));

      for (const call of calls) {
        if (new RegExp(call + RAW_STRING).test(source)) fail(`${file} has a text in a raw string, which isn't read.`);

        for (const match of source.matchAll(new RegExp(call + STRING, 'g'))) {
          found.add(unescaped(match.at(-1), file));
        }
      }
    }
  }

  return found;
}

/** What the validation calls the fields that aren't given a label: `last_name` is the "last name". */
function fieldNames() {
  const names = new Set();

  for (const file of globSync('src/http/**/*.rs')) {
    const source = withoutComments(readFileSync(file, 'utf8'));

    for (const [, body] of source.matchAll(/#\[laravel::input\b[^{]*\{\n(.*?)\n\}/gs)) {
      for (const [, attributes, name] of body.matchAll(/((?:^ {4}#\[.*?\]\n)*)^ {4}(?:pub )?(\w+):/gms)) {
        if (!attributes.includes('label = ')) names.add(name.replaceAll('_', ' '));
      }
    }
  }

  return names;
}

function withoutComments(source) {
  return source.replaceAll(/^\s*\/\/.*$/gm, '');
}

/** A text as Rust reads it. Only the escapes of a quote and of a backslash are known here. */
function unescaped(string, file) {
  return string.replaceAll(/\\([\s\S])/g, (escape, escaped) => {
    if (escaped !== '"' && escaped !== '\\') {
      fail(`${file} has a text with ${JSON.stringify(escape)}, which isn't read: "${string}".`);
    }

    return escaped;
  });
}

/** The order of `laravel lang:publish`, so that neither undoes what the other wrote. */
function byText([a], [b]) {
  const [first, second] = [a.toLowerCase(), b.toLowerCase()];
  if (first !== second) return first < second ? -1 : 1;

  return a < b ? -1 : 1;
}

function fail(reason) {
  console.error(`bin/translations.mjs: ${reason}`);
  process.exit(1);
}

function read(file) {
  try {
    return readFileSync(file, 'utf8');
  } catch {
    return null;
  }
}
