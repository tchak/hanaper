import { generateKeyBetween, generateNKeysBetween } from 'fractional-indexing';

import type { Row } from './answers';

/** The digits of the fractional part of a position, in their order. */
const DIGITS = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';

/** A row with the position it goes to. */
export interface Placed {
  key: string;
  position: string;
}

/**
 * A row added after the others, known by its lid until the server gives it an id. Its position ends with digits of
 * its own: two tabs that add a row after the same one at once would otherwise give both the same position.
 */
export function addedRow(rows: Row[], lid: string, tail = randomTail()): Row {
  return { key: lid, position: generateKeyBetween(rows.at(-1)?.position ?? null, null) + tail };
}

/** A few digits to end a position with, the last of which isn't 0, as no position ends with it. */
function randomTail(): string {
  const values = [...crypto.getRandomValues(new Uint8Array(4))];

  return values.map((value, index) => (index === 3 ? DIGITS[1 + (value % 61)] : DIGITS[value % 62])).join('');
}

/**
 * Where the row at the index goes to be moved by one, up (-1) or down (1): between the rows it then comes between,
 * so that no other row moves. When those share a position, which only the order of their keys tells apart, the
 * second and those of the same position after it go after the first, for the row to go between. None when it is the
 * first or the last already.
 */
export function moved(rows: Row[], index: number, by: -1 | 1): Placed[] {
  const past = index + by;

  if (past < 0 || past >= rows.length) return [];

  const others = rows.filter((_, other) => other !== index);
  const before = others[past - 1]?.position ?? null;
  const after = others[past]?.position ?? null;
  const { key } = rows[index];

  if (before === null || after === null || before < after) {
    return [{ key, position: generateKeyBetween(before, after) }];
  }

  const tied = others.slice(past).filter((row) => row.position <= before);
  const next = others[past + tied.length]?.position ?? null;
  const positions = generateNKeysBetween(before, next, tied.length);

  return [
    ...tied.map((row, at) => ({ key: row.key, position: positions[at] })),
    { key, position: generateKeyBetween(before, positions[0]) },
  ];
}

/** The rows in their order, by their positions as the server sorts them, then by their keys. */
export function inOrder(rows: Row[]): Row[] {
  const compare = (one: string, other: string) => (one < other ? -1 : one > other ? 1 : 0);

  return [...rows].sort((one, other) => compare(one.position, other.position) || compare(one.key, other.key));
}
