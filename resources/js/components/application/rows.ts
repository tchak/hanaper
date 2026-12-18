import { generateKeyBetween } from 'fractional-indexing';

import type { Row } from './answers';

/** A row added after the others, known by its lid until the server gives it an id. */
export function addedRow(rows: Row[], lid: string): Row {
  return { key: lid, position: generateKeyBetween(rows.at(-1)?.position ?? null, null) };
}

/**
 * Where the row at the index goes to be moved by one, up (-1) or down (1): between the rows it then comes between,
 * so that no other row moves. None when it is the first or the last already.
 */
export function movedPosition(rows: Row[], index: number, by: -1 | 1): string | null {
  const past = index + by;

  if (past < 0 || past >= rows.length) return null;

  const [before, after] = by === -1 ? [rows[past - 1], rows[past]] : [rows[past], rows[past + 1]];

  return generateKeyBetween(before?.position ?? null, after?.position ?? null);
}

/** The rows in their order, by their positions as the server sorts them, then by their keys. */
export function inOrder(rows: Row[]): Row[] {
  const compare = (one: string, other: string) => (one < other ? -1 : one > other ? 1 : 0);

  return [...rows].sort((one, other) => compare(one.position, other.position) || compare(one.key, other.key));
}
