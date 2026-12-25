import type { ChoiceOption, SchemaNode } from '../schema/types';

/** An answer as the server shows it, in the type of its field. */
export type Shown =
  | { type: 'text'; value: string }
  | { type: 'integer' | 'float'; value: number }
  /** Written out: `2024-05-10`, and with a time `2024-05-10T14:30:00`. */
  | { type: 'date' | 'datetime'; value: string }
  | { type: 'boolean'; value: boolean }
  | { type: 'choice'; value: ChoiceOption }
  | { type: 'choice_list'; value: ChoiceOption[] };

/**
 * A row of a repetition. It is known by its id once the server gave it one, and until then by the lid the page made
 * for it: the server takes either, so a write never waits for the answer to another.
 */
export interface Row {
  key: string;
  position: string;
}

/** The answers of a form, by the key of their field: see `answerKey`. */
export interface Answers {
  values: Record<string, Shown>;
  /** What the fields that a choice filled in were with, whatever was made of them since: left out when none was. */
  filled?: Record<string, Shown>;
  /** The live rows of each repetition, in their order. */
  rows: Record<string, Row[]>;
}

/** What the server sends of the answers of the form. */
export interface SentAnswers {
  /** When they were read, in milliseconds on the server's clock: they have every write saved before then. */
  read_at: number;
  /** The sequence of the application the answers were read at, which each write says it was made from. */
  sequence: number;
  values: Record<string, Shown>;
  /** As in `Answers`. */
  filled?: Record<string, Shown>;
  rows: Record<string, { id: string; position: string }[]>;
}

/** A field that a choice fills in, as the server has it once the choice is saved. */
export interface FilledIn {
  value: Shown | null;
  filled: Shown | null;
  /** Whether the latest version has something else by now than what it was filled in over. */
  in_conflict: boolean;
}

/** The fields a choice fills in, in the row it is in: none for one that is as the latest version has it. */
export type FilledFields = Record<string, FilledIn | null>;

export function answersOf({ values, filled, rows }: SentAnswers): Answers {
  return {
    values,
    filled,
    rows: Object.fromEntries(
      Object.entries(rows).map(([repetition, list]) => [
        repetition,
        list.map(({ id, position }) => ({ key: id, position })),
      ]),
    ),
  };
}

/** How the server names the answer to a field: by the field, and for one in a repetition by its row too. */
export function answerKey(field: string, row: string | null): string {
  return row === null ? field : `${field}:${row}`;
}

/** The field an answer is to, by its key. */
export function fieldOfKey(key: string): string {
  return key.split(':')[0];
}

/** The row an answer is in, by its key: none for one outside a repetition. */
export function rowOfKey(key: string): string | null {
  return key.split(':')[1] ?? null;
}

/** The key of what was last changed of a row, apart from what it holds: no node has a space in its id. */
export function rowKey(repetition: string, row: string): string {
  return `${repetition} ${row}`;
}

/** The repetition of the row whose change goes by the key, if it is one's. */
export function repetitionOfKey(key: string): string | null {
  return key.includes(' ') ? key.split(' ')[0] : null;
}

/**
 * The answer to the field. A boolean is a switch, which is off until it is switched on: it is never without an
 * answer.
 */
export function answerTo(answers: Answers, field: Pick<SchemaNode, 'id' | 'type'>, row: string | null): Shown | null {
  const shown = answers.values[answerKey(field.id, row)];

  if (shown) return shown;

  return field.type === 'boolean' ? { type: 'boolean', value: false } : null;
}

/** The value the server is sent for an answer, or for none, which clears the field. */
export function sentValue(shown: Shown | null): unknown {
  if (shown === null) return null;

  switch (shown.type) {
    case 'choice':
      return shown.value.id;
    case 'choice_list':
      return shown.value.map((option) => option.id);
    default:
      return shown.value;
  }
}

/** The answers with the one to a field changed, or taken away. */
export function withAnswer(answers: Answers, key: string, shown: Shown | null): Answers {
  const { [key]: _, ...values } = answers.values;

  return { ...answers, values: shown === null ? values : { ...values, [key]: shown } };
}

/** The answers with what a field was filled in with changed, or forgotten. */
export function withFilled(answers: Answers, key: string, shown: Shown | null): Answers {
  const { [key]: _, ...filled } = answers.filled ?? {};

  return { ...answers, filled: shown === null ? filled : { ...filled, [key]: shown } };
}

/** Whether a text is as good as no answer, as it is for the server: blank, or only spaces. */
export function isBlank(text: string): boolean {
  // Not `trim()`, which goes by a list of spaces of its own.
  return /^\p{White_Space}*$/u.test(text);
}
