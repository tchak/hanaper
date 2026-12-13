import type { ReactNode } from 'react';
import {
  Cell as AriaCell,
  Column as AriaColumn,
  Row as AriaRow,
  Table as AriaTable,
  TableBody as AriaTableBody,
  TableHeader as AriaTableHeader,
  type CellProps,
  type ColumnProps,
  type RowProps,
  type TableBodyProps,
  type TableHeaderProps,
  TableLayout,
  type TableProps,
  Virtualizer,
} from 'react-aria-components';

const focusRing = '-outline-offset-2 outline-focus data-focus-visible:outline-2';

/** The heights, in pixels, the rows are placed by: a virtualized table can't take them from its styles. */
const layoutOptions = { rowHeight: 48, headingHeight: 44 };

/**
 * A table of records, one per row, which only renders the rows in view: it can hold thousands. It
 * grows with its rows up to most of the screen's height, then scrolls under its header.
 *
 * Give it an `aria-label`, and mark the column that names a row with `isRowHeader`. Columns share
 * the table's width unless they are given a `width` or a `minWidth`; what doesn't fit in a cell is
 * cut short. Once the columns are wider together than the table, it scrolls sideways.
 *
 * Columns that come from data are given to the header and to each row as their `columns`, which
 * then take a function of a column for children. The body is told of them in its `dependencies`,
 * so its rows follow when they change.
 */
export function Table(props: Omit<TableProps, 'className' | 'style'>) {
  return (
    <div className="overflow-hidden rounded-box border border-line bg-surface">
      <Virtualizer layout={TableLayout} layoutOptions={layoutOptions}>
        {/*
          The margin tucks the last row's border under the frame's, so the table doesn't end on two
          lines. An empty table has no rows to take its height from, so it is given one.
        */}
        <AriaTable
          {...props}
          className="-mb-px max-h-[70vh] w-full scroll-pt-11 overflow-auto text-left text-sm has-[[data-empty]]:min-h-40"
        />
      </Virtualizer>
    </div>
  );
}

export function TableHeader<T extends object>(props: Omit<TableHeaderProps<T>, 'className' | 'style'>) {
  return <AriaTableHeader {...props} className="size-full border-b border-line bg-surface" />;
}

export function Column({ children, ...props }: Omit<ColumnProps, 'className' | 'style' | 'children'> & Content) {
  return (
    <AriaColumn {...props} className={`flex h-full items-center px-4 font-medium text-fg-muted ${focusRing}`}>
      <span className="truncate">{children}</span>
    </AriaColumn>
  );
}

/** Pass `renderEmptyState` to say what the table has nothing of while it has no rows. */
export function TableBody<T extends object>(props: Omit<TableBodyProps<T>, 'className' | 'style'>) {
  return (
    <AriaTableBody
      {...props}
      className="data-empty:flex data-empty:items-center data-empty:justify-center data-empty:p-8 data-empty:text-fg-muted"
    />
  );
}

export function Row<T extends object>(props: Omit<RowProps<T>, 'className' | 'style'>) {
  return <AriaRow {...props} className={`size-[inherit] border-b border-line ${focusRing}`} />;
}

export function Cell({ children, ...props }: Omit<CellProps, 'className' | 'style' | 'children'> & Content) {
  return (
    <AriaCell {...props} className={`flex h-full items-center px-4 ${focusRing}`}>
      <span className="truncate">{children}</span>
    </AriaCell>
  );
}

interface Content {
  children: ReactNode;
}
