import { expect, test } from 'vite-plus/test';

import type { SchemaNode } from '../schema/types';
import type { Answers, Shown } from './answers';
import {
  type Change,
  type Conflict,
  changesForReviewers,
  changesOf,
  conflictsShown,
  pagesInConflict,
  saysTheSame,
} from './changes';
import { hiddenBy } from './visibility';

function node(id: string, type: SchemaNode['type'], extra: Partial<SchemaNode> = {}): SchemaNode {
  return { id, type, label: id, description: null, audience: 'everyone', edits: 0, children: [], ...extra };
}

const text = (value: string): Shown => ({ type: 'text', value });
const on = (value: boolean): Shown => ({ type: 'boolean', value });

const pages = [
  node('about', 'page', {
    children: [
      node('name', 'text'),
      node('member', 'boolean'),
      node('number', 'text', { condition: ['=', 'node:member', true] }),
    ],
  }),
  node('family', 'page', {
    children: [node('children', 'repetition', { children: [node('child', 'text'), node('age', 'integer')] })],
  }),
];

const main: Answers = {
  values: {
    name: text('Ada'),
    member: on(true),
    number: text('42'),
    'child:rb': text('Byron'),
    'child:rc': text('Annabella'),
  },
  rows: {
    children: [
      { key: 'rb', position: 'a0' },
      { key: 'rc', position: 'a1' },
    ],
  },
};

const written = (shown: Shown | null | undefined) => (shown ? JSON.stringify(shown.value) : 'none');

/** Each change on a line, as it reads. */
const lines = (changes: Change[]) =>
  changes.map((change) => {
    switch (change.type) {
      case 'answer':
        return `${change.field.id}${change.row ? `:${change.row}` : ''} ${written(change.before)} > ${written(change.after)}`;
      case 'row_moved':
        return `${change.type} ${change.row} to ${change.number}`;
      default:
        return `${change.type} ${change.row} ${change.answers.map(({ shown }) => written(shown)).join()}`;
    }
  });

test('two answers are the same when they say the same', () => {
  expect(saysTheSame({ type: 'text', value: 'Ada' }, { type: 'text', value: 'Ada ' })).toBe(true);
  expect(saysTheSame({ type: 'text', value: ' ' }, null)).toBe(true);
  const list = (...ids: string[]): Shown => ({
    type: 'choice_list',
    value: ids.map((id) => ({ id, label: id, value: null })),
  });

  expect(saysTheSame(null, on(false))).toBe(true);
  expect(saysTheSame(null, on(true))).toBe(false);
  expect(saysTheSame(list('red', 'blue'), list('blue', 'red'))).toBe(true);
  expect(saysTheSame(list('red'), list('blue', 'red'))).toBe(false);
  expect(
    saysTheSame(
      { type: 'choice', value: { id: 'red', label: 'Red', value: null } },
      { type: 'choice', value: { id: 'red', label: 'Bright red', value: null } },
    ),
  ).toBe(true);
  expect(saysTheSame(null, { type: 'integer', value: 0 })).toBe(false);
});

test('nothing is changed until something is', () => {
  expect(changesOf(pages, main, structuredClone(main))).toEqual([]);
});

test('tells what is changed, and what that hides, in the order of the form', () => {
  const corrected = {
    ...main,
    values: { ...main.values, member: on(false), name: text('Ada King'), 'child:rc': text('Anne') },
  };

  expect(lines(changesOf(pages, main, corrected))).toEqual([
    'name "Ada" > "Ada King"',
    'member true > false',
    'number "42" > none',
    'child:rc "Annabella" > "Anne"',
  ]);
});

test('tells which entry an answer that is changed is in', () => {
  const corrected = { ...main, values: { ...main.values, name: text('Ada King'), 'child:rc': text('Anne') } };
  const entries = changesOf(pages, main, corrected).map(
    (change) => change.type === 'answer' && change.entry && [change.entry.repetition.id, change.entry.number],
  );

  expect(entries).toEqual([null, ['children', 2]]);
});

test('tells the rows that are added, removed and moved', () => {
  const rows = [
    { key: 'rc', position: 'Zz' },
    { key: 'rb', position: 'a0' },
  ];

  expect(lines(changesOf(pages, main, { ...main, rows: { children: rows } }))).toEqual(['row_moved rc to 1']);

  const added = {
    values: { ...main.values, 'child:lid-1': text('Ralph') },
    rows: { children: [main.rows.children[1], { key: 'lid-1', position: 'a2' }] },
  };
  expect(lines(changesOf(pages, main, added))).toEqual(['row_removed rb "Byron"', 'row_added lid-1 "Ralph"']);
});

test('finds the pages that hold what is in conflict', () => {
  const ids = (found: SchemaNode[]) => found.map(({ id }) => id);

  expect(pagesInConflict(pages, [])).toEqual([]);
  expect(ids(pagesInConflict(pages, [{ type: 'answer', field: 'child', row: 'rb' }]))).toEqual(['family']);
  expect(
    ids(
      pagesInConflict(pages, [
        { type: 'row_changed', repetition: 'children', row: 'rb' },
        { type: 'answer', field: 'name', row: null },
      ]),
    ),
  ).toEqual(['about', 'family']);
});

test('leaves out the conflicts over what the answers hide, until they show it again', () => {
  const guarded = [
    node('about', 'page', {
      children: [
        node('member', 'boolean'),
        node('number', 'text', { condition: ['=', 'node:member', true] }),
        node('children', 'repetition', {
          condition: ['=', 'node:member', true],
          children: [node('child', 'text'), node('school', 'text', { condition: ['present?', 'node:child'] })],
        }),
      ],
    }),
  ];
  const answers: Answers = {
    values: { member: on(true), number: text('42'), 'child:rb': text('Byron') },
    rows: {
      children: [
        { key: 'rb', position: 'a0' },
        { key: 'rc', position: 'a1' },
      ],
    },
  };
  const conflicts: Conflict[] = [
    { type: 'answer', field: 'member', row: null },
    { type: 'answer', field: 'number', row: null },
    { type: 'answer', field: 'school', row: 'rb' },
    { type: 'answer', field: 'school', row: 'rc' },
    { type: 'row_moved', repetition: 'children', row: 'rb' },
    { type: 'row_deleted', repetition: 'children', row: 'rd', position: 'a2', values: {} },
  ];
  const shown = (given: Answers) => conflictsShown(conflicts, hiddenBy(guarded, given));

  // The entry that names no child has no school to tell.
  expect(shown(answers)).toEqual(conflicts.filter((conflict) => conflict.row !== 'rc'));
  expect(shown({ ...answers, values: { ...answers.values, member: on(false) } })).toEqual([conflicts[0]]);
});

test('tells apart what a correction does to the fields for the reviewers', () => {
  const forReviewers = { audience: 'reviewers' } as const;
  const nodes = [
    node('about', 'page', {
      children: [
        node('name', 'text'),
        node('desk', 'text', forReviewers),
        node('children', 'repetition', { children: [node('child', 'text'), node('school', 'text', forReviewers)] }),
      ],
    }),
  ];
  const before = { ...main, values: { ...main.values, desk: text('North') } };
  const after: Answers = {
    values: {
      ...before.values,
      name: text('Ada King'),
      desk: text('South'),
      'child:rd': text('Ralph'),
      'school:rd': text('Eton'),
    },
    rows: { children: [...main.rows.children, { key: 'rd', position: 'a2' }] },
  };

  const changes = changesForReviewers(nodes, before, after);

  expect(lines(changes)).toEqual(['desk "North" > "South"', 'school:rd none > "Eton"']);
  expect(changes[1]).toMatchObject({ entry: { number: 3 } });
  expect(changesForReviewers(nodes, before, { ...before, values: { ...before.values, name: text('A') } })).toEqual([]);
});
