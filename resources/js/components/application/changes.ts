import { trimmed } from '../../text';
import { holdsNodes, type SchemaNode } from '../schema/types';
import { type Answers, answerKey, answerTo, isBlank, type Row, type SentAnswers, type Shown } from './answers';
import { hiddenBy, placed } from './visibility';

/** Something the latest version has by now that isn't what the user was shown when they changed it. */
export type Conflict =
  | { type: 'answer'; field: string; row: string | null }
  /** The row was moved, or it was changed while the user removed it. */
  | { type: 'row_moved' | 'row_changed'; repetition: string; row: string }
  /** The row was removed while the user changed it: with where it goes and what it holds once it is put back. */
  | { type: 'row_deleted'; repetition: string; row: string; position: string; values: Record<string, Shown> };

/** A correction as the server sends it, along with the form as it is corrected. */
export interface SentCorrection {
  id: string;
  /** The answers of the latest version of the application, which the correction changes. */
  main: SentAnswers;
  conflicts: Conflict[];
}

export interface FieldAnswer {
  field: SchemaNode;
  shown: Shown | null;
}

/** What a correction changes, as the reviewers will see it. */
export type Change =
  | {
      type: 'answer';
      field: SchemaNode;
      row: string | null;
      /** Which of the entries of a repetition it is in: none for a field outside any. */
      entry: { repetition: SchemaNode; number: number } | null;
      before: Shown | null;
      after: Shown | null;
    }
  | { type: 'row_added' | 'row_removed'; repetition: SchemaNode; row: string; answers: FieldAnswer[] }
  | { type: 'row_moved'; repetition: SchemaNode; row: string; number: number };

/** Whether two answers to a field are the same, as the server tells it: a switch left alone is off, and a list has no order. */
export function saysTheSame(one: Shown | null, other: Shown | null): boolean {
  return said(one) === said(other);
}

function said(shown: Shown | null): string {
  if (shown === null) return 'null';

  switch (shown.type) {
    case 'choice':
      return JSON.stringify(shown.value.id);
    case 'choice_list':
      return shown.value.length === 0 ? 'null' : JSON.stringify(shown.value.map((option) => option.id).sort());
    case 'boolean':
      return shown.value ? 'true' : 'null';
    case 'text':
      return isBlank(shown.value) ? 'null' : JSON.stringify(trimmed(shown.value));
    default:
      return JSON.stringify(shown.value);
  }
}

/** Whether the conflict is about the row, or an answer in it. */
export function isAboutRow(conflict: Conflict, row: string): boolean {
  return conflict.row === row;
}

/** The node a conflict is shown with: the field, or the repetition of the row. */
export function nodeOf(conflict: Conflict): string {
  return conflict.type === 'answer' ? conflict.field : conflict.repetition;
}

/**
 * The conflicts that are left to settle, as the server tells them: those over what the answers show. One over a field
 * that they hide, or over a row of a repetition that they hide, is shown nowhere and is dropped when the changes are
 * sent. It is left again once the answers show what it is about.
 */
export function conflictsShown(conflicts: Conflict[], hidden: ReadonlySet<string>): Conflict[] {
  return conflicts.filter(
    (conflict) =>
      !hidden.has(conflict.type === 'answer' ? answerKey(conflict.field, conflict.row) : conflict.repetition),
  );
}

/** The pages that hold what is in conflict, in their order. */
export function pagesInConflict(pages: SchemaNode[], conflicts: Conflict[]): SchemaNode[] {
  return pages.filter((page) => {
    const held = new Set(placed([page]).map(({ node }) => node.id));

    return conflicts.some((conflict) => held.has(nodeOf(conflict)));
  });
}

/** What is answered in the row of a repetition, in the order of its fields: those that are shown, and not left blank. */
export function answersInRow(
  repetition: SchemaNode,
  row: string,
  answers: Answers,
  hidden: ReadonlySet<string>,
): FieldAnswer[] {
  return fieldsOf(repetition.children)
    .filter((field) => !hidden.has(answerKey(field.id, row)))
    .map((field) => ({ field, shown: answerTo(answers, field, row) }))
    .filter(({ shown }) => !saysTheSame(shown, null));
}

/**
 * What a correction changes of the latest version, in the order of the form. An answer that is hidden is none, before
 * and after: what the changes hide is taken away when they are sent.
 */
export function changesOf(
  pages: SchemaNode[],
  main: Answers,
  corrected: Answers,
  hiddenBefore = hiddenBy(pages, main),
  hiddenAfter = hiddenBy(pages, corrected),
): Change[] {
  const shownIn = (answers: Answers, hidden: Set<string>, field: SchemaNode, row: string | null) =>
    hidden.has(answerKey(field.id, row)) ? null : answerTo(answers, field, row);
  const changed = (
    field: SchemaNode,
    row: string | null,
    entry: Extract<Change, { type: 'answer' }>['entry'],
  ): Change[] => {
    const before = shownIn(main, hiddenBefore, field, row);
    const after = shownIn(corrected, hiddenAfter, field, row);

    return saysTheSame(before, after) ? [] : [{ type: 'answer', field, row, entry, before, after }];
  };

  return placed(pages).flatMap(({ node, repetition }) => {
    if (node.type === 'repetition') {
      const before = hiddenBefore.has(node.id) ? [] : (main.rows[node.id] ?? []);
      const after = hiddenAfter.has(node.id) ? [] : (corrected.rows[node.id] ?? []);
      const moved = movedRows(before, after);

      return [
        ...before
          .filter((row) => !has(after, row))
          .map((row): Change => ({
            type: 'row_removed',
            repetition: node,
            row: row.key,
            answers: answersInRow(node, row.key, main, hiddenBefore),
          })),
        ...after.flatMap((row, index): Change[] => {
          if (!has(before, row)) {
            const answers = answersInRow(node, row.key, corrected, hiddenAfter);

            return [{ type: 'row_added', repetition: node, row: row.key, answers }];
          }

          return [
            ...(moved.has(row.key)
              ? [{ type: 'row_moved' as const, repetition: node, row: row.key, number: index + 1 }]
              : []),
            ...fieldsOf(node.children).flatMap((field) =>
              changed(field, row.key, { repetition: node, number: index + 1 }),
            ),
          ];
        }),
      ];
    }

    return repetition === null && isField(node) ? changed(node, null, null) : [];
  });
}

/**
 * What a correction does to the fields for the reviewers only, which its form doesn't have: those that are filled in or
 * hidden once it is merged. Those of an entry it adds are told one by one, the entry being told with the form.
 */
export function changesForReviewers(pages: SchemaNode[], main: Answers, merged: Answers): Change[] {
  return changesOf(pages, main, merged).flatMap((change): Change[] => {
    if (change.type === 'answer') return change.field.audience === 'reviewers' ? [change] : [];

    const { repetition, row } = change;
    if (repetition.audience === 'reviewers') return [change];
    if (change.type !== 'row_added') return [];

    const number = (merged.rows[repetition.id] ?? []).findIndex(({ key }) => key === row) + 1;

    return change.answers
      .filter(({ field }) => field.audience === 'reviewers')
      .map(({ field, shown }) => ({
        type: 'answer',
        field,
        row,
        entry: { repetition, number },
        before: null,
        after: shown,
      }));
  });
}

/** The rows that were given another place, when the order of those that stay isn't what it was. */
function movedRows(before: Row[], after: Row[]): Set<string> {
  const [stayedBefore, stayedAfter] = [
    before.filter((row) => has(after, row)),
    after.filter((row) => has(before, row)),
  ];

  if (stayedBefore.every((row, index) => row.key === stayedAfter[index].key)) return new Set();

  const positions = new Map(stayedBefore.map(({ key, position }) => [key, position]));

  return new Set(stayedAfter.filter(({ key, position }) => positions.get(key) !== position).map(({ key }) => key));
}

function has(rows: Row[], { key }: Row): boolean {
  return rows.some((row) => row.key === key);
}

function fieldsOf(nodes: SchemaNode[]): SchemaNode[] {
  return placed(nodes)
    .map(({ node }) => node)
    .filter(isField);
}

function isField(node: SchemaNode): boolean {
  return !holdsNodes(node) && node.type !== 'notice';
}
