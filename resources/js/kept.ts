import { useState } from 'react';

/**
 * The value, as the server sent it, made of what there was before wherever that is the same: what a component draws
 * from a part that did not change is then left as it is, though every answer of the server comes as new objects.
 */
export function useKept<T>(value: T): T {
  const [kept, setKept] = useState(value);
  const next = keep(kept, value);

  if (next !== kept) setKept(next);

  return next;
}

/** `after`, with the parts of `before` that are equal to its own. The items of a list that have an `id` go by it. */
export function keep<T>(before: T, after: T): T {
  return reuse(before, after) as T;
}

function reuse(before: unknown, after: unknown): unknown {
  if (Array.isArray(before) && Array.isArray(after)) {
    const byId = new Map(before.filter(hasId).map((item) => [item.id, item]));
    const items = after.map((item: unknown, index) => reuse(hasId(item) ? byId.get(item.id) : before[index], item));

    return items.length === before.length && items.every((item, index) => Object.is(item, before[index]))
      ? before
      : items;
  }

  if (isRecord(before) && isRecord(after)) {
    const entries = Object.entries(after).map(([key, value]) => [key, reuse(before[key], value)] as const);

    return entries.length === Object.keys(before).length &&
      entries.every(([key, value]) => key in before && Object.is(value, before[key]))
      ? before
      : Object.fromEntries(entries);
  }

  return after;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function hasId(value: unknown): value is { id: unknown } {
  return isRecord(value) && 'id' in value;
}
