import { useState } from 'react';

/**
 * The value, as the server sent it, made of what there was before wherever that is the same: what a component draws
 * from a part that did not change is then left as it is, though every answer of the server comes as new objects.
 */
export function useKept<T>(value: T): T {
  const [last, setLast] = useState({ sent: value, kept: value });

  if (last.sent === value) return last.kept;

  const kept = keep(last.kept, value);
  setLast({ sent: value, kept });

  return kept;
}

/** `after`, with the parts of `before` that are equal to its own. Items of a list go by their `id` when it tells them apart. */
export function keep<T>(before: T, after: T): T {
  return reuse(before, after) as T;
}

function reuse(before: unknown, after: unknown): unknown {
  if (Array.isArray(before) && Array.isArray(after)) {
    const identified = before.filter(hasId);
    const byId = new Map(identified.map((item) => [item.id, item]));
    // What is wrong with a form can be told twice of the same node, whose id then says nothing of which is which.
    const isById = byId.size === identified.length;
    const items = after.map((item: unknown, index) =>
      reuse(isById && hasId(item) ? byId.get(item.id) : before[index], item),
    );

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
