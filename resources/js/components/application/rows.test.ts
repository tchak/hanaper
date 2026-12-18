import { describe, expect, test } from 'vite-plus/test';

import type { Row } from './answers';
import { addedRow, inOrder, moved } from './rows';

const rows = (...positions: string[]): Row[] => positions.map((position, index) => ({ key: `r${index}`, position }));

/** The keys of the rows in their order once the row at the index is moved. */
function order(list: Row[], index: number, by: -1 | 1): string[] {
  const placed = new Map(moved(list, index, by).map(({ key, position }) => [key, position]));

  return inOrder(list.map((row) => ({ ...row, position: placed.get(row.key) ?? row.position }))).map(({ key }) => key);
}

describe('a row added', () => {
  test('goes after the others, with a position that two tabs adding one at once do not share', () => {
    const list = rows('a0', 'a1');
    const one = addedRow(list, 'lid-1');
    const other = addedRow(list, 'lid-2');

    expect(one.position > 'a1').toBe(true);
    expect(one.position).not.toBe(other.position);
    // As the server checks a position: letters and digits, with no 0 at the end.
    expect(one.position).toMatch(/^[0-9A-Za-z]+[1-9A-Za-z]$/);
  });

  test('ends its position with the digits it is given', () => {
    expect(addedRow([], 'lid', 'Xy1').position).toBe('a0Xy1');
  });
});

describe('a row moved', () => {
  test('goes between the rows it then comes between, and no other moves', () => {
    expect(moved(rows('a0', 'a1', 'a2'), 2, -1)).toEqual([{ key: 'r2', position: expect.any(String) }]);
    expect(order(rows('a0', 'a1', 'a2'), 2, -1)).toEqual(['r0', 'r2', 'r1']);
    expect(order(rows('a0', 'a1', 'a2'), 0, 1)).toEqual(['r1', 'r0', 'r2']);
  });

  test('goes nowhere past the first or the last', () => {
    expect(moved(rows('a0', 'a1'), 0, -1)).toEqual([]);
    expect(moved(rows('a0', 'a1'), 1, 1)).toEqual([]);
  });

  test('makes room between two rows of the same position', () => {
    expect(order(rows('a0', 'a1', 'a1'), 0, 1)).toEqual(['r1', 'r0', 'r2']);
    expect(order(rows('a0', 'a1', 'a1', 'a1', 'a2'), 0, 1)).toEqual(['r1', 'r0', 'r2', 'r3', 'r4']);
  });

  test('makes room among rows of its own position', () => {
    expect(order(rows('a1', 'a1', 'a1'), 2, -1)).toEqual(['r0', 'r2', 'r1']);
    expect(order(rows('a1', 'a1', 'a1'), 0, 1)).toEqual(['r1', 'r0', 'r2']);
  });
});
