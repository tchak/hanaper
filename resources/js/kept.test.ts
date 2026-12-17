import { expect, test } from 'vite-plus/test';

import { keep } from './kept';

const name = { id: 'name', label: 'Name', children: [] };
const age = { id: 'age', label: 'Age', children: [], condition: ['=', 'node:name', 1] };
const household = { id: 'household', label: 'Household', children: [name, age] };

test('keeps all of what is sent again as it was', () => {
  const before = { nodes: [household], types: { name: 'text', age: 'integer' }, limit: null };

  expect(keep(before, { ...structuredClone(before), types: { age: 'integer', name: 'text' } })).toBe(before);
});

test('renews what changed and what holds it, and nothing else', () => {
  const before = { nodes: [household, age], issues: ['no_fields'] };
  const after = structuredClone(before);
  after.nodes[0].children[0].label = 'First name';

  const kept = keep(before, after);

  expect(kept).toEqual(after);
  expect(kept.nodes[0].children[1]).toBe(age);
  expect(kept.nodes[1]).toBe(age);
  expect(kept.issues).toBe(before.issues);
});

test('finds the items of a list where they went', () => {
  const kept = keep([name, age], structuredClone([household, age, name]));

  expect(kept).toEqual([household, age, name]);
  expect(kept[1]).toBe(age);
  expect(kept[2]).toBe(name);
});

test('keeps a list whose items share an id as it was', () => {
  const before = [
    { id: 'name', issue: 'empty_container' },
    { id: 'name', issue: 'incomplete_condition' },
  ];

  expect(keep(before, structuredClone(before))).toBe(before);
  expect(keep(before, structuredClone([before[1]]))).toEqual([before[1]]);
});

test('tells a list that is shorter, or a property that is gone, from what there was', () => {
  expect(keep([name, age], structuredClone([name]))).toEqual([name]);

  const { condition: _condition, ...unconditional } = age;
  expect(keep<object>(age, unconditional)).toEqual(unconditional);
  expect(keep<object>({ min: undefined }, { max: undefined })).toStrictEqual({ max: undefined });
});
