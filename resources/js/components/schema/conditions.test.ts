import { describe, expect, test } from 'vite-plus/test';

import vectors from '../../../../tests/fixtures/conditions.json';
import {
  blankRow,
  clashesOf,
  conditionOf,
  dependentsOf,
  formOf,
  isIncomplete,
  isOutOfScope,
  isSameCondition,
  type Placement,
  placementOf,
  type RuleRow,
  sourcesAmong,
  withOperator,
  withSource,
} from './conditions';
import { catalogue, node } from './testFixtures';
import type { Condition, Contradiction, NodeType, SchemaNode } from './types';

function row(changes: Partial<RuleRow>): RuleRow {
  return { ...blankRow(0), ...changes };
}

describe('placementOf', () => {
  const nodes = [
    node('name', 'text'),
    node('score', 'integer', { audience: 'reviewers' }),
    node('help', 'notice'),
    node('household', 'section', {
      condition: ['present?', 'node:name'],
      children: [
        node('size', 'integer'),
        node('children', 'repetition', { children: [node('child', 'text'), node('age', 'integer')] }),
      ],
    }),
    node('country', 'choice'),
  ];
  const ids = ({ sources }: Placement) => sources.map((source) => source.node.id);

  test('offers the fields ahead of the node, and not what holds or explains others', () => {
    expect(ids(placementOf(nodes, { id: 'size' }, 'everyone', catalogue))).toEqual(['name']);
  });

  test('offers the fields for reviewers to a node that is for them only', () => {
    expect(ids(placementOf(nodes, { id: 'size' }, 'reviewers', catalogue))).toEqual(['name', 'score']);
  });

  test('offers the fields of a repetition to the nodes it holds only', () => {
    expect(ids(placementOf(nodes, { id: 'age' }, 'everyone', catalogue))).toEqual(['name', 'size', 'child']);
    expect(ids(placementOf(nodes, { id: 'country' }, 'everyone', catalogue))).toEqual(['name', 'size']);
  });

  test('places a node to add after another past what that one holds', () => {
    const placement = placementOf(nodes, { parent: null, after: 'household' }, 'everyone', catalogue);

    expect(ids(placement)).toEqual(['name', 'size']);
    expect(placement.conditioned).toEqual([]);
  });

  test('places a node to add first in another ahead of what that one holds', () => {
    const placement = placementOf(nodes, { parent: 'household', after: null }, 'everyone', catalogue);

    expect(ids(placement)).toEqual(['name']);
    expect(placement.conditioned.map(({ id }) => id)).toEqual(['household']);
  });

  test('has nothing to offer the first node of a schema', () => {
    expect(ids(placementOf(nodes, { parent: null, after: null }, 'everyone', catalogue))).toEqual([]);
  });

  test('tells the sections a field is in', () => {
    const { sources } = placementOf(nodes, { id: 'age' }, 'everyone', catalogue);

    expect(sources.at(-1)?.path).toEqual(['household', 'children']);
  });
});

describe('what a node may depend on, as the server tells it', () => {
  type Written = Pick<SchemaNode, 'id' | 'type' | 'label'> & Partial<SchemaNode>;
  const complete = ({ id, type, children = [], ...properties }: Written): SchemaNode =>
    node(id, type, { ...properties, children: children.map(complete) });
  const nodes = (vectors.schema.nodes as unknown as Written[]).map(complete);

  const types: NodeType[] = [
    'text',
    'text_long',
    'integer',
    'float',
    'boolean',
    'choice',
    'choice_list',
    'date',
    'datetime',
  ];
  const everyField = {
    ...catalogue,
    fields: types.map((type) => ({ type, value_type: 'text' as const, operators: [] })),
  };
  const audienceOf = (id: string, among = nodes): SchemaNode['audience'] | undefined => {
    for (const each of among) {
      const audience = each.id === id ? each.audience : audienceOf(id, each.children);
      if (audience) return audience;
    }
  };

  test.each(vectors.scope)('$name', ({ target, sources }) => {
    const placement = placementOf(nodes, { id: target }, audienceOf(target) ?? 'everyone', everyField);

    expect(placement.sources.map((source) => source.node.id)).toEqual(sources);
  });
});

describe('a condition as it is edited', () => {
  test.each<[string, Condition]>([
    ['a rule on its own', ['>=', 'node:age', 18]],
    ['several rules', ['or', ['>=', 'node:age', 18], ['in', 'node:country', 'fr', 'be']]],
    ['a rule in the making', [null, null]],
  ])('comes back as it was: %s', (_, condition) => {
    expect(conditionOf(formOf(condition))).toEqual(condition);
  });

  test('is none once it is turned off, whatever its rules', () => {
    expect(conditionOf({ ...formOf(['>=', 'node:age', 18]), enabled: false })).toBeNull();
    expect(conditionOf(formOf(undefined))).toBeNull();
  });

  test('is the same when only what joins a single rule differs', () => {
    const form = formOf(['>=', 'node:age', 18]);

    expect(isSameCondition(form, { ...form, combinator: 'or' })).toBe(true);
    expect(isSameCondition(form, formOf(['>=', 'node:age', 21]))).toBe(false);
  });
});

describe('a rule as it is edited', () => {
  test('keeps its operator when its next field takes it, and loses its values', () => {
    const rule = row({ source: 'age', operator: '!=', values: [18] });

    expect(withSource(rule, node('country', 'choice'), catalogue)).toEqual(
      row({ source: 'country', operator: '!=', values: [] }),
    );
  });

  test('takes the first operator of its next field otherwise', () => {
    const rule = row({ source: 'age', operator: '>=', values: [18] });

    expect(withSource(rule, node('name', 'text'), catalogue).operator).toBe('blank?');
  });

  test('keeps as many values as its next operator takes', () => {
    const rule = row({ source: 'country', operator: 'in', values: ['fr', 'be'] });

    expect(withOperator(rule, '=', catalogue).values).toEqual(['fr']);
    expect(withOperator(rule, 'present?', catalogue).values).toEqual([]);
  });

  test('is out of scope once those who see the node no longer see its field', () => {
    const nodes = [node('score', 'integer', { audience: 'reviewers' }), node('reason', 'text')];
    const rule = row({ source: 'score' });

    expect(isOutOfScope(rule, placementOf(nodes, { id: 'reason' }, 'reviewers', catalogue).sources)).toBe(false);
    expect(isOutOfScope(rule, placementOf(nodes, { id: 'reason' }, 'everyone', catalogue).sources)).toBe(true);
    expect(isOutOfScope(row({}), placementOf(nodes, { id: 'reason' }, 'everyone', catalogue).sources)).toBe(false);
  });

  test('is incomplete until it has its field, its operator and its value', () => {
    expect(isIncomplete(row({}), catalogue)).toBe(true);
    expect(isIncomplete(row({ source: 'age' }), catalogue)).toBe(true);
    expect(isIncomplete(row({ source: 'age', operator: '>=' }), catalogue)).toBe(true);
    expect(isIncomplete(row({ source: 'age', operator: '>=', values: [18] }), catalogue)).toBe(false);
    expect(isIncomplete(row({ source: 'age', operator: 'present?' }), catalogue)).toBe(false);
  });
});

describe('sourcesAmong', () => {
  test('finds the fields in the order of the schema, with the labels of what holds them', () => {
    const nodes = [node('household', 'section', { children: [node('size', 'integer')] }), node('country', 'choice')];

    expect(sourcesAmong(nodes, ['country', 'size'])).toEqual([
      { node: nodes[0].children[0], path: ['household'] },
      { node: nodes[1], path: [] },
    ]);
  });
});

describe('clashesOf', () => {
  const onAge: Contradiction = { column: 'node:age', rules: [[2], [0]], others: [], limited: false };
  const never = (contradictions: Contradiction[]) => clashesOf({ contradictions });

  test('tells the rows of the rules that leave a field nothing to be, in their order', () => {
    expect(never([onAge])).toEqual([{ field: 'age', rows: [0, 2], nodes: [], limited: false }]);
  });

  test('puts a rule on its own, which is at no place, in the first row', () => {
    expect(never([{ ...onAge, rules: [[]], limited: true }])).toEqual([
      { field: 'age', rows: [0], nodes: [], limited: true },
    ]);
  });

  test('tells the other nodes whose rules have a part, and the rows of the rules that need them shown', () => {
    const others = [
      { node: 'household', place: [], needed_by: null },
      { node: 'salary', place: [0], needed_by: [3] },
      { node: 'salary', place: [1], needed_by: [3] },
    ];

    expect(never([{ ...onAge, rules: [[1]], others }])).toEqual([
      { field: 'age', rows: [1, 3], nodes: ['household', 'salary'], limited: false },
    ]);
  });

  test('tells once what reads the same, whichever rules of another node it comes from', () => {
    const through = (place: number[]): Contradiction => ({
      ...onAge,
      rules: [[0]],
      others: [{ node: 'salary', place, needed_by: [1] }],
    });

    expect(never([through([0]), through([1])])).toHaveLength(1);
  });

  test('tells what keeps each of the rules a condition is never met by', () => {
    const rules = [
      { place: [0], contradictions: [{ ...onAge, rules: [[0]], limited: true }] },
      { place: [2], contradictions: [{ ...onAge, column: 'node:size', rules: [[2]] }] },
    ];

    expect(clashesOf({ rules })).toEqual([
      { field: 'age', rows: [0], nodes: [], limited: true },
      { field: 'size', rows: [2], nodes: [], limited: false },
    ]);
  });
});

describe('dependentsOf', () => {
  const section = node('household', 'section', {
    children: [node('size', 'integer'), node('rooms', 'integer', { condition: ['>', 'node:size', 1] })],
  });
  const nodes = [section, node('reason', 'text', { condition: ['and', ['present?', 'node:size'], [null, null]] })];

  test('finds what depends on what a node holds when that goes with it, and leaves out what goes too', () => {
    expect(dependentsOf(nodes, section, true).map(({ id }) => id)).toEqual(['reason']);
  });

  test('finds nothing when what the node holds stays', () => {
    expect(dependentsOf(nodes, section, false)).toEqual([]);
  });
});
