import { fits, holdsNodes, onPage, type Place, type SchemaLimits, type SchemaNode, within } from './types';

/** Where a node can be moved: first in `parent`, or right after `after`. */
export interface Destination {
  /** The node that would hold it. */
  parent: SchemaNode;
  after: SchemaNode | null;
  /** How many nodes of its page it would be in. */
  depth: number;
}

/**
 * Everywhere else the node can be moved on the pages, in their order: the server would refuse any other place. A node
 * stays on its side of a repetition, and fits where it goes along with what it holds.
 */
export function destinationsOf(pages: SchemaNode[], moved: SchemaNode, limits: SchemaLimits): Destination[] {
  const found: (Destination & { repetition: string | null })[] = [];
  let origin: string | null = null;

  function visit(parent: SchemaNode, place: Place, repetition: string | null, depth: number) {
    const list = parent.children;
    const canHold = fitsWhole(moved, place, limits);
    const current = list.findIndex((node) => node.id === moved.id);

    if (current !== -1) origin = repetition;
    if (canHold && current !== 0) found.push({ parent, after: null, depth, repetition });

    list.forEach((node, index) => {
      // It goes neither into itself nor after itself.
      if (index === current) return;

      if (holdsNodes(node)) {
        visit(node, within(node, place), node.type === 'repetition' ? node.id : repetition, depth + 1);
      }

      // Right after the node ahead of it is where it already is.
      if (canHold && index !== current - 1) found.push({ parent, after: node, depth, repetition });
    });
  }

  for (const page of pages) visit(page, onPage, null, 0);

  return found
    .filter(({ repetition }) => repetition === origin)
    .map(({ parent, after, depth }) => ({ parent, after, depth }));
}

/** Whether the node fits there with all it holds. */
function fitsWhole(node: SchemaNode, place: Place, limits: SchemaLimits): boolean {
  return (
    fits(node.type, place, limits) && node.children.every((child) => fitsWhole(child, within(node, place), limits))
  );
}
