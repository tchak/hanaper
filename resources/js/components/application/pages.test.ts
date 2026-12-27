import { describe, expect, test } from 'vite-plus/test';

import vectors from '../../../../tests/fixtures/validation.json';
import type { SchemaNode } from '../schema/types';
import type { Answers, Shown } from './answers';
import {
  lacksOf,
  lacksForDecision,
  latestNow,
  pageIn,
  refusalsByKey,
  type Unmet,
  unmetIn,
  urlOf,
  visiblePages,
} from './pages';
import { hiddenBy, placed } from './visibility';

function node(id: string, type: SchemaNode['type'], extra: Partial<SchemaNode> = {}): SchemaNode {
  return { id, type, label: id, description: null, audience: 'everyone', edits: 0, children: [], ...extra };
}

const answers = (values: Answers['values'], rows: Answers['rows'] = {}): Answers => ({ values, rows });

describe('the page shown', () => {
  const pages = [node('one', 'page'), node('two', 'page'), node('three', 'page')];
  const shown = visiblePages(pages, new Set(['two']));

  test('is the one the URL names', () => {
    expect(pageIn('/applications/app?page=three', shown)?.id).toBe('three');
  });

  test('is the first one when the URL names none that is shown', () => {
    expect(pageIn('/applications/app', shown)?.id).toBe('one');
    expect(pageIn('/applications/app?page=two', shown)?.id).toBe('one');
    expect(pageIn('/applications/app?page=gone', shown)?.id).toBe('one');
  });

  test('is named in the URL in place of another', () => {
    expect(urlOf('/applications/app?page=one&tab=x', 'three')).toBe('/applications/app?page=three&tab=x');
    expect(urlOf('/applications/app', 'one')).toBe('/applications/app?page=one');
  });
});

/** Whether the page lacks nothing. */
const isComplete = (...asked: Parameters<typeof lacksOf>) => lacksOf(...asked).length === 0;

describe('a page', () => {
  const page = node('page', 'page', {
    children: [
      node('name', 'text', { required: true }),
      node('consents', 'boolean', { required: true }),
      node('nickname', 'text'),
      node('why', 'text', { required: true, condition: ['=', 'node:consents', false] }),
      node('children', 'repetition', { children: [node('child', 'text', { required: true })] }),
    ],
  });
  const done = {
    name: { type: 'text', value: 'Ada' },
    consents: { type: 'boolean', value: true },
  } as const;

  test('is complete once every required field it shows is answered', () => {
    expect(isComplete(page, answers(done), new Set(['why']))).toBe(true);
    expect(isComplete(page, answers({ ...done, name: { type: 'text', value: '  ' } }), new Set(['why']))).toBe(false);
  });

  test('is not complete while the server refuses one of its answers', () => {
    const refused = { nickname: 'The answer can be 10 characters long.' };

    expect(isComplete(page, answers(done), new Set(['why']), refused)).toBe(false);
  });

  test('asks a required switch to be on', () => {
    expect(isComplete(page, answers({ name: done.name }), new Set(['why']))).toBe(false);
  });

  test('lacks each field once, with the rows it lacks something in, and what the server refused to save', () => {
    const rows = {
      children: [
        { key: 'rbbb', position: 'a0' },
        { key: 'rccc', position: 'a1' },
      ],
    };
    const lacks = lacksOf(page, answers({ consents: done.consents }, rows), new Set(['why']), { nickname: 'No.' });

    expect(lacks.map(({ field, lacks: what, rows: count }) => [field.id, what, count])).toEqual([
      ['name', 'required', 1],
      ['nickname', 'saving', 1],
      ['child', 'required', 2],
    ]);
  });

  test('asks nothing of what the answers hide, and asks each row of a repetition', () => {
    expect(isComplete(page, answers(done), new Set())).toBe(false);

    const rows = { children: [{ key: 'rbbb', position: 'a0' }] };
    expect(isComplete(page, answers(done, rows), new Set(['why']))).toBe(false);
    expect(isComplete(page, answers(done, rows), new Set(['why', 'child:rbbb']))).toBe(true);
    expect(
      isComplete(page, answers({ ...done, 'child:rbbb': { type: 'text', value: 'Byron' } }, rows), new Set(['why'])),
    ).toBe(true);
  });
});

interface Vector {
  name: string;
  /** Whom the fields it asks of are for: everyone, when it doesn't say. */
  audience?: SchemaNode['audience'];
  values: Record<string, string | number | boolean | string[]>;
  rows: Record<string, string[]>;
  unmet: [string, string | null, Unmet['requirement']][];
}

/** The nodes as the server sends them: with the children of every one, if only none. */
function complete(nodes: Partial<SchemaNode>[]): SchemaNode[] {
  return nodes.map((each) => ({ ...each, children: complete(each.children ?? []) }) as SchemaNode);
}

/** The answer to the field, written the way the vectors write its type, as the server shows it. */
function shown(field: SchemaNode, written: Vector['values'][string]): Shown {
  const option = (id: string) => ({ id, label: id, value: null });

  switch (field.type) {
    case 'choice':
      return { type: 'choice', value: option(written as string) };
    case 'choice_list':
      return { type: 'choice_list', value: (written as string[]).map(option) };
    case 'text_long':
      return { type: 'text', value: written as string };
    default:
      return { type: field.type, value: written } as Shown;
  }
}

describe('the answers to a form', () => {
  const nodes = complete(vectors.schema.nodes as Partial<SchemaNode>[]);
  const fields = new Map(placed(nodes).map(({ node: field }) => [field.id, field]));

  for (const vector of vectors.cases as unknown as Vector[]) {
    test(vector.name, () => {
      const values = Object.fromEntries(
        Object.entries(vector.values).map(([key, written]) => [key, shown(fields.get(key.split(':')[0])!, written)]),
      );
      const rows = Object.fromEntries(
        Object.entries(vector.rows).map(([repetition, ids]) => [repetition, ids.map((key) => ({ key, position: '' }))]),
      );
      const given = answers(values, rows);

      const unmet = unmetIn(nodes, given, hiddenBy(nodes, given), vectors.now, vector.audience);

      expect(unmet.map(Object.values)).toEqual(vector.unmet);
    });
  }
});

describe('the time it is', () => {
  test('is where the day is the furthest along, to the minute', () => {
    expect(latestNow(new Date('2024-05-09T12:00:30Z'))).toBe('2024-05-10T02:00');
  });
});

describe('the refusals of a submission', () => {
  test('go on their fields, in the rows where the form finds what they lack', () => {
    const unmet: Unmet[] = [
      { field: 'child', row: 'rccc', requirement: 'required' },
      { field: 'age', row: null, requirement: 'max' },
    ];

    expect(refusalsByKey({ child: 'Answer it.', name: 'Answer it.' }, unmet, {}, {})).toEqual({
      'child:rccc': 'Answer it.',
    });
  });

  test('stay for as long as the answer that was refused does', () => {
    const unmet: Unmet[] = [{ field: 'age', row: null, requirement: 'max' }];
    const age = (value: number): Answers['values'] => ({ age: { type: 'integer', value } });
    const refusals = (given: Answers['values'], submitted: Answers['values']) =>
      refusalsByKey({ age: 'Refused.' }, unmet, given, submitted);

    expect(refusals(age(200), age(200))).toEqual({ age: 'Refused.' });
    expect(refusals(age(200), {})).toEqual({});
    expect(refusals(age(200), age(300))).toEqual({});
  });
});

describe('what a decision lacks', () => {
  const score = node('score', 'integer', { audience: 'reviewers', required: true, max: 10 });
  const form = [node('about', 'page', { children: [node('name', 'text', { required: true }), score] })];
  const found = (values: Parameters<typeof answers>[0]) => {
    const { missing, problems } = lacksForDecision(form, answers(values), new Set());
    const told = (lacking: typeof missing) =>
      lacking.flatMap(({ lacks }) => lacks.map(({ field, lacks: what }) => [field.id, what]));

    return { missing: told(missing), problems: told(problems) };
  };

  test('is what the reviewers have to answer, the rest being only told', () => {
    expect(found({})).toEqual({ missing: [['score', 'required']], problems: [['name', 'required']] });
    expect(found({ name: { type: 'text', value: 'Ada' }, score: { type: 'integer', value: 11 } })).toEqual({
      missing: [],
      problems: [['score', 'max']],
    });
  });

  test('is nothing an applicant is asked for', () => {
    expect(lacksOf(form[0], answers({}), new Set()).map(({ field }) => field.id)).toEqual(['name']);
  });
});
