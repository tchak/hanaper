import { trimmed } from '../../text';
import { holdsNodes, type SchemaNode } from '../schema/types';
import { type Answers, answerKey, answerTo, isBlank, repetitionOfKey, type Shown } from './answers';
import { placed } from './visibility';

/** The pages the answers don't hide, in their order. */
export function visiblePages(pages: SchemaNode[], hidden: Set<string>): SchemaNode[] {
  return pages.filter((page) => !hidden.has(page.id));
}

/** The key of the step after the pages, from which a draft is submitted: no node has a dash in its id. */
export const REVIEW = 'review-and-submit';

/** The step a URL names with `?page=`, if any: a page, or the step that is no page of the form. */
export function stepIn(url: string): string | null {
  return new URLSearchParams(url.split('?')[1]).get('page');
}

/** The page a URL names with `?page=`: one that is shown, or else the first that is. */
export function pageIn(url: string, pages: SchemaNode[]): SchemaNode | null {
  const id = stepIn(url);

  return pages.find((page) => page.id === id) ?? pages[0] ?? null;
}

/** The URL with the page in it in place of any other, which keeps the rest of its query. */
export function urlOf(url: string, page: string): string {
  const [path, query] = url.split('?');
  const params = new URLSearchParams(query);
  params.set('page', page);

  return `${path}?${params}`;
}

/** What the schema asks of an answer, named as the attribute of the field that asks it, as the server names it. */
export type Requirement = 'required' | 'max_length' | 'positive' | 'min' | 'max' | 'past';

/** A requirement a field doesn't meet, in its row for a field in a repetition. */
export interface Unmet {
  field: string;
  row: string | null;
  requirement: Requirement;
}

/**
 * The time it is where the day is the furthest along, in UTC+14, to the minute: `2024-05-10T02:00`. The dates of a
 * form are in no time zone, so none is in the future until it is everywhere, as the server has it.
 */
export function latestNow(at: Date = new Date()): string {
  return new Date(at.getTime() + 14 * 60 * 60 * 1000).toISOString().slice(0, 'YYYY-MM-DDTHH:MM'.length);
}

/** What a field of a page lacks: a requirement it doesn't meet, or an answer the server refused to save. */
export interface Lack {
  field: SchemaNode;
  lacks: Requirement | 'saving';
  /** In how many rows, for a field in a repetition. */
  rows: number;
}

/**
 * What the fields a page shows lack, each once, in their order: what the schema asks of them, in each row of a
 * repetition, and an answer that the server refused to save, which it then doesn't have. A page is complete once it
 * lacks nothing.
 */
export function lacksOf(
  page: SchemaNode,
  answers: Answers,
  hidden: Set<string>,
  refused: Record<string, string> = {},
  now: string = latestNow(),
  audience: SchemaNode['audience'] = 'everyone',
): Lack[] {
  const unmet = unmetIn([page], answers, hidden, now, audience);
  const lacks = new Map<string, Lack>();

  for (const { node, row } of shownFields([page], answers, hidden, audience)) {
    const requirement =
      answerKey(node.id, row) in refused
        ? 'saving'
        : unmet.find((each) => each.field === node.id && each.row === row)?.requirement;
    if (requirement === undefined) continue;

    const known = lacks.get(node.id);
    if (known) known.rows += 1;
    else lacks.set(node.id, { field: node, lacks: requirement, rows: 1 });
  }

  return [...lacks.values()];
}

/** Whether a page is filled in: see `lacksOf`. */
export function isComplete(
  page: SchemaNode,
  answers: Answers,
  hidden: Set<string>,
  refused: Record<string, string> = {},
  now: string = latestNow(),
): boolean {
  return lacksOf(page, answers, hidden, refused, now).length === 0;
}

/**
 * The keys of what the server refused to save and the pages still show: the answers to their fields, and the changes to
 * the rows of their repetitions. What was refused in a row that is gone by now, or in a field that is hidden, is left
 * out, and so is a row that couldn't be added: the form no longer has it.
 */
export function refusedIn(
  pages: SchemaNode[],
  answers: Answers,
  hidden: Set<string>,
  refused: Record<string, string>,
  audience: SchemaNode['audience'] = 'everyone',
): string[] {
  const keys = Object.keys(refused);
  if (keys.length === 0) return [];

  const fields = new Set(shownFields(pages, answers, hidden, audience).map(({ node, row }) => answerKey(node.id, row)));
  const repetitions = new Set(
    placed(pages)
      .filter(({ node }) => node.type === 'repetition' && !hidden.has(node.id))
      .map(({ node }) => node.id),
  );

  return keys.filter((key) => fields.has(key) || repetitions.has(repetitionOfKey(key) ?? ''));
}

/**
 * The refusals of a submission, which the server gives once per field, put on that field in the rows where the
 * form's own rules find what it lacks, by their keys. One the form no longer finds is left out: the field was
 * answered since.
 */
export function refusalsByKey(errors: Record<string, string>, unmet: Unmet[]): Record<string, string> {
  return Object.fromEntries(
    unmet.filter(({ field }) => field in errors).map(({ field, row }) => [answerKey(field, row), errors[field]]),
  );
}

/**
 * What the fields for the audience that the answers show don't meet, as the server tells it when the form is submitted:
 * in the order of the schema, each field in the rows of its repetition in their order. Each is checked on its answer
 * as it is shown, counted in its unit as its bounds are. A switch answers once it is on, and a text once it holds more
 * than spaces. `now` is the time it is where the day is the furthest along (`latestNow`). What the answers hide asks
 * for nothing.
 */
export function unmetIn(
  nodes: SchemaNode[],
  answers: Answers,
  hidden: Set<string>,
  now: string,
  audience: SchemaNode['audience'] = 'everyone',
): Unmet[] {
  return shownFields(nodes, answers, hidden, audience).flatMap(({ node, row }) => {
    const requirement = unmetBy(node, answerTo(answers, node, row), now);

    return requirement ? [{ field: node.id, row, requirement }] : [];
  });
}

/** What the fields of a page lack, for a page that lacks something. */
export interface Lacking {
  page: SchemaNode;
  lacks: Lack[];
}

/**
 * What the answers of an application under review lack for a decision: `missing` holds it back, the fields for the
 * reviewers only that have to be answered, and `problems` is only told, whatever else the form asks for.
 */
export function lacksForDecision(
  nodes: SchemaNode[],
  answers: Answers,
  hidden: Set<string>,
  now: string = latestNow(),
): { missing: Lacking[]; problems: Lacking[] } {
  const lacking = (isKept: (lack: Lack) => boolean) =>
    visiblePages(nodes, hidden)
      .map((page) => ({
        page,
        lacks: (['everyone', 'reviewers'] as const)
          .flatMap((audience) => lacksOf(page, answers, hidden, {}, now, audience))
          .filter(isKept),
      }))
      .filter(({ lacks }) => lacks.length > 0);
  const isMissing = ({ field, lacks }: Lack) => field.audience === 'reviewers' && lacks === 'required';

  return { missing: lacking(isMissing), problems: lacking((lack) => !isMissing(lack)) };
}

/** The fields for the audience that the answers show, in each row of their repetition. */
function shownFields(nodes: SchemaNode[], answers: Answers, hidden: Set<string>, audience: SchemaNode['audience']) {
  return placed(nodes)
    .filter(
      ({ node }) =>
        !holdsNodes(node) && node.type !== 'notice' && (node.audience === 'reviewers') === (audience === 'reviewers'),
    )
    .flatMap(({ node, repetition }) =>
      (repetition ? (answers.rows[repetition.id] ?? []).map((row) => row.key) : [null]).map((row) => ({ node, row })),
    )
    .filter(({ node, row }) => !hidden.has(answerKey(node.id, row)));
}

function unmetBy(field: SchemaNode, shown: Shown | null, now: string): Requirement | null {
  const isUnanswered =
    shown === null ||
    (shown.type === 'text' && isBlank(shown.value)) ||
    (shown.type === 'choice_list' && shown.value.length === 0) ||
    (shown.type === 'boolean' && !shown.value);

  if (isUnanswered) return field.required ? 'required' : null;

  switch (shown.type) {
    case 'text':
      return field.max_length != null && Array.from(trimmed(shown.value)).length > field.max_length
        ? 'max_length'
        : null;
    case 'integer':
    case 'float': {
      const [min, max] = [field.min, field.max].map((bound) => (typeof bound === 'number' ? bound : null));

      if (field.positive && shown.value < 0) return 'positive';
      if (min !== null && shown.value < min) return 'min';
      if (max !== null && shown.value > max) return 'max';

      return null;
    }
    case 'date':
    case 'datetime': {
      // Written out, a date or a moment to the minute compares as it comes in time.
      const length = shown.type === 'date' ? 'YYYY-MM-DD'.length : 'YYYY-MM-DDTHH:MM'.length;
      const value = shown.value.slice(0, length);
      const [min, max] = [field.min, field.max].map((bound) =>
        typeof bound === 'string' ? bound.slice(0, length) : null,
      );

      if (field.past && value > now.slice(0, length)) return 'past';
      if (min !== null && value < min) return 'min';
      if (max !== null && value > max) return 'max';

      return null;
    }
    default:
      return null;
  }
}
