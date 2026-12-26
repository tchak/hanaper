import { describe, expect, test } from 'vite-plus/test';

import type { Source } from './conditions';
import { byPath, fillFields, fillTargets, heldFills, isFilledByApplicants, targetsFor } from './fills';
import type { FileColumn } from './optionImport';
import { node } from './testFixtures';
import type { NodeType } from './types';

const ids = (sources: Source[]) => sources.map((source) => source.node.id);

describe('fillTargets', () => {
  const nodes = [
    node('name', 'text'),
    node('town', 'choice'),
    node('place', 'section', { children: [node('inhabitants', 'integer')] }),
    node('score', 'integer', { audience: 'reviewers' }),
    node('help', 'notice'),
    node('region', 'choice'),
    node('stays', 'repetition', { children: [node('hotel', 'choice'), node('stars', 'integer')] }),
    node('notes', 'text_long'),
  ];

  test('offers the fields after the choice, other choices among them, but for what is repeated', () => {
    expect(ids(fillTargets(nodes, { id: 'town' }, 'everyone'))).toEqual(['inhabitants', 'score', 'region', 'notes']);
    expect(fillTargets(nodes, { id: 'town' }, 'everyone')[0].path).toEqual(['place']);
  });

  test('offers a choice of a repetition the fields of its row', () => {
    expect(ids(fillTargets(nodes, { id: 'hotel' }, 'everyone'))).toEqual(['stars']);
  });

  test('offers a choice for the reviewers the fields that are for them too', () => {
    expect(ids(fillTargets(nodes, { id: 'town' }, 'reviewers'))).toEqual(['score']);
  });

  test('offers a choice to add the fields after its place', () => {
    expect(ids(fillTargets(nodes, { parent: null, after: 'place' }, 'everyone'))).toEqual(['score', 'region', 'notes']);
    expect(ids(fillTargets(nodes, { parent: 'place', after: null }, 'everyone'))).toEqual([
      'inhabitants',
      'score',
      'region',
      'notes',
    ]);
  });

  test('leaves out what another choice fills in, and not what the choice does itself', () => {
    const fills = [{ node: 'notes', column: { index: 2, header: null } }];
    const options = { source: 'option_set', option_set_id: 'towns', version: 1, fills } as const;
    const filling = nodes.map((node) => (node.id === 'town' ? { ...node, options: { ...options, fills } } : node));

    expect(ids(fillTargets(filling, { id: 'region' }, 'everyone'))).toEqual([]);
    expect(ids(fillTargets(filling, { id: 'town' }, 'everyone'))).toContain('notes');
  });
});

test('byPath puts together the fields that the same node holds', () => {
  const target = (id: string, ...path: string[]) => ({ node: node(id, 'text'), path });
  const targets = [
    target('name', 'You'),
    target('email', 'You'),
    target('city', 'You', 'Address'),
    target('age', 'You'),
  ];

  expect(byPath(targets).map(({ path, nodes }) => [path, nodes.map(({ id }) => id)])).toEqual([
    ['You', ['name', 'email']],
    ['You › Address', ['city']],
    ['You', ['age']],
  ]);
});

test('tells the fields that what applicants pick fills in', () => {
  const filling = (audience: 'everyone' | 'reviewers', field: string) =>
    node('town', 'choice', {
      audience,
      options: {
        source: 'option_set',
        option_set_id: 'towns',
        version: 1,
        fills: [{ node: field, column: { index: 1, header: null } }],
      },
    });

  expect(isFilledByApplicants([filling('everyone', 'desk')], 'desk', 'text')).toBe(true);
  expect(isFilledByApplicants([filling('reviewers', 'desk')], 'desk', 'text')).toBe(false);
  expect(isFilledByApplicants([filling('everyone', 'notes')], 'desk', 'text')).toBe(false);
  // Nor does it matter where the options are kept.
  const listing = node('town', 'choice', {
    options: { source: 'inline', items: [], fills: [{ node: 'desk', column: null }] },
  });
  expect(isFilledByApplicants([listing], 'desk', 'text')).toBe(true);
  // It was just given a type that nothing fills in.
  expect(isFilledByApplicants([filling('everyone', 'desk')], 'desk', 'choice_list')).toBe(false);
  expect(isFilledByApplicants([filling('everyone', 'desk')], 'desk', 'choice')).toBe(true);
});

describe('the fields the columns of a file fill in', () => {
  const column = (index: number, types: NodeType[]): FileColumn => ({ index, header: null, cells: [], types });
  const targets = [node('inhabitants', 'integer'), node('notes', 'text')].map((node) => ({ node, path: [] }));
  const population = column(2, ['text', 'integer']);
  const since = column(3, ['text', 'date']);

  test('are those that take what the column has, each from one column', () => {
    expect(ids(targetsFor(population, targets, {}))).toEqual(['inhabitants', 'notes']);
    expect(ids(targetsFor(since, targets, {}))).toEqual(['notes']);
    expect(ids(targetsFor(since, targets, { 2: 'notes' }))).toEqual([]);
    expect(ids(targetsFor(population, targets, { 2: 'notes' }))).toEqual(['inhabitants', 'notes']);
  });

  test('are given up with a column that no longer has what they take, or is no longer offered', () => {
    const picked = { 2: 'inhabitants', 3: 'notes' };

    expect(heldFills([population, since], targets, picked)).toEqual(picked);
    expect(heldFills([column(2, ['text']), since], targets, picked)).toEqual({ 3: 'notes' });
    expect(heldFills([population], targets, picked)).toEqual({ 2: 'inhabitants' });
  });

  test('are each sent under their place', () => {
    expect(fillFields({ 2: 'inhabitants', 5: 'notes' })).toEqual({
      'fills[0][column]': '2',
      'fills[0][node]': 'inhabitants',
      'fills[1][column]': '5',
      'fills[1][node]': 'notes',
    });
  });
});
