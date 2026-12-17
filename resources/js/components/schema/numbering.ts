import type { SchemaNode } from './types';

/**
 * The numbers of the sections by their ids, such as `2.1.` for the first section in the second one. What a repetition
 * holds is numbered on its own, from 1, the way its depth is counted. The sections for the reviewers only have none,
 * for applicants not to find numbers missing. Pages have none either, and their sections follow from one to the next.
 */
export function sectionNumbers(nodes: SchemaNode[]): Map<string, string> {
  const numbers = new Map<string, string>();

  /** Numbers the sections of the list from the one after `last`, and returns the last number given. */
  function visit(list: SchemaNode[], prefix: string, last = 0): number {
    for (const node of list) {
      // All it holds is for the reviewers only too.
      if (node.audience === 'reviewers') continue;

      if (node.type === 'section') {
        const number = `${prefix}${++last}.`;
        numbers.set(node.id, number);
        visit(node.children, number);
      } else if (node.type === 'page') {
        last = visit(node.children, prefix, last);
      } else {
        visit(node.children, '');
      }
    }

    return last;
  }

  visit(nodes, '');

  return numbers;
}
