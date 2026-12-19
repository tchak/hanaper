import type { I18n } from '@lingui/core';
import { msg, plural } from '@lingui/core/macro';

import type { Shown } from '../application/answers';
import { writtenAnswer } from '../application/summary';
import type { AggregateFillable } from '../schema/types';

/**
 * What a line of the table shows in the columns of the form, by the ids of their nodes: the answer to a field, and
 * how many rows a repetition has. A column that is hidden, or has nothing to show, is left out.
 */
export type LineValues = Record<string, Shown>;

/** The line of a row of one of an application's repetitions, under the application's own. */
export interface RowLine {
  /** The repetition the row is of. */
  repetition: string;
  /** The row's id, which stays the same when rows are moved or deleted, unlike its place. */
  id: string;
  values: LineValues;
}

/** What an application's lines hold: its own, and those of the rows of each repetition a column is in. */
export interface Lines {
  id: string;
  values: LineValues;
  /** The repetitions in the order of the form, the rows of each in their order. */
  rows: RowLine[];
}

/** A line of the table, as its tree holds it: an application, with its rows under it, or one of these rows. */
export interface TableItem<A extends Lines> {
  id: string;
  application: A;
  /** The row the line is of, or none for the application's own. */
  row: RowLine | null;
  children: TableItem<A>[];
}

/** The applications as the items of the table's tree: each with the lines of its rows under it, for it to unfold. */
export function tableItems<A extends Lines>(applications: A[]): TableItem<A>[] {
  return applications.map((application) => ({
    id: application.id,
    application,
    row: null,
    children: application.rows.map((row) => ({
      // A row's id is the application's own, so it is told apart from those of the others.
      id: `${application.id}/${row.id}`,
      application,
      row,
      children: [],
    })),
  }));
}

/** What a line shows in the column of a node: an answer as the summary writes it, or how many rows a repetition has. */
export function cellText(i18n: I18n, column: AggregateFillable, values: LineValues): string | null {
  const shown = values[column.id] ?? null;

  if (column.type === 'repetition') {
    if (shown?.type !== 'integer') return null;

    const count = shown.value;

    return i18n._(
      msg({
        comment: 'In the applications table, how many rows an application filled in for something the form repeats',
        message: plural(count, { one: '# row', other: '# rows' }),
      }),
    );
  }

  return writtenAnswer(i18n, column, shown);
}
