import { describe, expect, test } from 'vite-plus/test';

import {
  blankRow,
  conditionOf,
  dependentsOf,
  formOf,
  isIncomplete,
  isOutOfScope,
  isSameCondition,
  type Placement,
  placementOf,
  type RuleRow,
  withOperator,
  withSource,
} from './conditions';
import { catalogue, node } from './testFixtures';
import type { Condition } from './types';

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

    expect(isOutOfScope(rule, placementOf(nodes, { id: 'reason' }, 'reviewers', catalogue))).toBe(false);
    expect(isOutOfScope(rule, placementOf(nodes, { id: 'reason' }, 'everyone', catalogue))).toBe(true);
    expect(isOutOfScope(row({}), placementOf(nodes, { id: 'reason' }, 'everyone', catalogue))).toBe(false);
  });

  test('is incomplete until it has its field, its operator and its value', () => {
    expect(isIncomplete(row({}), catalogue)).toBe(true);
    expect(isIncomplete(row({ source: 'age' }), catalogue)).toBe(true);
    expect(isIncomplete(row({ source: 'age', operator: '>=' }), catalogue)).toBe(true);
    expect(isIncomplete(row({ source: 'age', operator: '>=', values: [18] }), catalogue)).toBe(false);
    expect(isIncomplete(row({ source: 'age', operator: 'present?' }), catalogue)).toBe(false);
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
