import { setupI18n } from '@lingui/core';
import { expect, test } from 'vite-plus/test';

import type { AggregateFillable, NodeType } from '../schema/types';
import { cellText, tableItems } from './lines';

const i18n = setupI18n({ locale: 'en-GB', messages: { 'en-GB': {} } });

function column(id: string, type: NodeType, unit: AggregateFillable['unit'] = null): AggregateFillable {
  return {
    id,
    type,
    unit,
    label: id,
    description: null,
    audience: 'everyone',
    path: [],
    repetition: null,
    removed: false,
  };
}

test('puts the lines of the rows of an application under it', () => {
  const alice = { repetition: 'kids', id: 'r1', values: { name: { type: 'text' as const, value: 'Alice' } } };
  const bob = { repetition: 'kids', id: 'r2', values: {} };
  const [first, second] = tableItems([
    { id: 'a1', values: {}, rows: [alice, bob] },
    { id: 'a2', values: {}, rows: [] },
  ]);

  expect(first.row).toBeNull();
  expect(first.children.map((item) => [item.id, item.row])).toEqual([
    ['a1/r1', alice],
    ['a1/r2', bob],
  ]);
  expect(first.children[0].application.id).toBe('a1');
  expect(second.children).toEqual([]);
});

test('writes a value out as the summary does', () => {
  const distance = column('distance', 'integer', 'm');

  expect(cellText(i18n, distance, { distance: { type: 'integer', value: 5000 } })).toBe('5,000\u00a0m');
  expect(cellText(i18n, distance, {})).toBeNull();
});

test('counts the rows of a repetition', () => {
  const kids = column('kids', 'repetition');

  expect(cellText(i18n, kids, { kids: { type: 'integer', value: 1 } })).toBe('1 row');
  expect(cellText(i18n, kids, { kids: { type: 'integer', value: 3 } })).toBe('3 rows');
  expect(cellText(i18n, kids, {})).toBeNull();
});
