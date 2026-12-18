import type { SchemaNode } from '../schema/types';
import { type Answers, answerKey, answerTo } from './answers';

/** The pages the answers don't hide, in their order. */
export function visiblePages(pages: SchemaNode[], hidden: Set<string>): SchemaNode[] {
  return pages.filter((page) => !hidden.has(page.id));
}

/** The page a URL names with `?page=`: one that is shown, or else the first that is. */
export function pageIn(url: string, pages: SchemaNode[]): SchemaNode | null {
  const id = new URLSearchParams(url.split('?')[1]).get('page');

  return pages.find((page) => page.id === id) ?? pages[0] ?? null;
}

/** The URL with the page in it in place of any other, which keeps the rest of its query. */
export function urlOf(url: string, page: string): string {
  const [path, query] = url.split('?');
  const params = new URLSearchParams(query);
  params.set('page', page);

  return `${path}?${params}`;
}

/**
 * Whether a page is filled in: every required field it shows has an answer, in each row of a repetition, and none had
 * its last answer refused by the server, which then doesn't have it. A required switch has to be on. What the answers
 * hide asks for nothing.
 */
export function isComplete(
  page: SchemaNode,
  answers: Answers,
  hidden: Set<string>,
  refused: Record<string, string> = {},
): boolean {
  const filled = (nodes: SchemaNode[], row: string | null): boolean =>
    nodes
      .filter((node) => !hidden.has(answerKey(node.id, row)))
      .every((node) => {
        if (node.type === 'repetition') {
          return (answers.rows[node.id] ?? []).every((entry) => filled(node.children, entry.key));
        }
        if (node.type === 'section') return filled(node.children, row);

        return !(answerKey(node.id, row) in refused) && (!node.required || isAnswered(node, answers, row));
      });

  return filled(page.children, null);
}

function isAnswered(field: SchemaNode, answers: Answers, row: string | null): boolean {
  const shown = answerTo(answers, field, row);

  switch (shown?.type) {
    case undefined:
      return false;
    case 'text':
      return shown.value.trim() !== '';
    case 'boolean':
      return shown.value;
    case 'choice_list':
      return shown.value.length > 0;
    default:
      return true;
  }
}
