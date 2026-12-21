import { sectionNumbers } from '../schema/numbering';
import type { SchemaNode } from '../schema/types';
import { type Answers, answerKey } from './answers';
import { placed } from './visibility';

/**
 * The numbers of the sections the answers show, by their keys: those of `sectionNumbers`, but for what the answers
 * hide, which isn't counted, for none to be missing. Each row of a repetition hides sections of its own.
 */
export function shownNumbers(pages: SchemaNode[], answers: Answers, hidden: Set<string>): Map<string, string> {
  const numbers = new Map<string, string>();

  function number(nodes: SchemaNode[], row: string | null) {
    for (const [id, given] of sectionNumbers(shownIn(nodes, row, hidden))) numbers.set(answerKey(id, row), given);
  }

  number(pages, null);

  for (const { node } of placed(pages)) {
    if (node.type !== 'repetition') continue;

    for (const row of answers.rows[node.id] ?? []) number(node.children, row.key);
  }

  return numbers;
}

/** The nodes the answers show in the row, without what a repetition holds, which is in rows of its own. */
function shownIn(nodes: SchemaNode[], row: string | null, hidden: Set<string>): SchemaNode[] {
  return nodes
    .filter((node) => !hidden.has(answerKey(node.id, row)))
    .map((node) => ({ ...node, children: node.type === 'repetition' ? [] : shownIn(node.children, row, hidden) }));
}
