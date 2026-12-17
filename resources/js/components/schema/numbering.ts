import type { SchemaNode } from './types';

/**
 * The numbers of the sections by their ids, such as `2.1.` for the first section in the second one. What a repetition
 * holds is numbered on its own, from 1, the way its depth is counted. The sections for the reviewers only have none,
 * for applicants not to find numbers missing.
 */
export function sectionNumbers(nodes: SchemaNode[]): Map<string, string> {
  const numbers = new Map<string, string>();

  function visit(list: SchemaNode[], prefix: string) {
    let last = 0;

    for (const node of list) {
      // All it holds is for the reviewers only too.
      if (node.audience === 'reviewers') continue;

      if (node.type === 'section') {
        const number = `${prefix}${++last}.`;
        numbers.set(node.id, number);
        visit(node.children, number);
      } else {
        visit(node.children, '');
      }
    }
  }

  visit(nodes, '');

  return numbers;
}
