import type { SchemaNode } from './types';

/** The id of the page that the node is, or that holds it, however deep. None for a node the form doesn't have. */
export function pageHolding(pages: SchemaNode[], id: string | null): string | null {
  return (id !== null && pages.find((page) => isWithin(page, id))?.id) || null;
}

function isWithin(node: SchemaNode, id: string): boolean {
  return node.id === id || node.children.some((child) => isWithin(child, id));
}

/**
 * The page to show once the pages changed while `shown` was: one that the user was adding or, when the one that was shown is
 * gone, the one ahead of it, or the first.
 */
export function pageToShow(
  before: SchemaNode[],
  after: SchemaNode[],
  shown: string | null,
  isAdding: boolean,
): string | null {
  const isIn = (pages: SchemaNode[], id: string | null) => pages.some((page) => page.id === id);
  const added = isAdding ? after.find((page) => !isIn(before, page.id)) : undefined;

  if (added) return added.id;
  if (isIn(after, shown)) return shown;

  const ahead = before
    .slice(
      0,
      Math.max(
        0,
        before.findIndex((page) => page.id === shown),
      ),
    )
    .reverse();

  return (ahead.find((page) => isIn(after, page.id)) ?? after[0])?.id ?? null;
}
