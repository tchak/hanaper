import {
  Cell as AriaCell,
  Column as AriaColumn,
  Row as AriaRow,
  Table as AriaTable,
  TableBody as AriaTableBody,
  type CellProps,
  type ColumnProps,
  type RowProps,
  type TableBodyProps,
  type TableProps,
} from 'react-aria-components';

export { TableHeader } from 'react-aria-components';

const focusRing = '-outline-offset-2 outline-zinc-900 data-focus-visible:outline-2 dark:outline-zinc-100';

/** A table of records, one per row. Give it an `aria-label`, and mark the column that names a row with `isRowHeader`. */
export function Table(props: Omit<TableProps, 'className' | 'style'>) {
  return (
    <div className="overflow-x-auto rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
      <AriaTable {...props} className="w-full border-collapse text-left text-sm" />
    </div>
  );
}

export function Column(props: Omit<ColumnProps, 'className' | 'style'>) {
  return (
    <AriaColumn
      {...props}
      className={`border-b border-zinc-200 px-4 py-3 font-medium whitespace-nowrap text-zinc-600 dark:border-zinc-800 dark:text-zinc-400 ${focusRing}`}
    />
  );
}

/** Pass `renderEmptyState` to say what the table has nothing of while it has no rows. */
export function TableBody<T extends object>(props: Omit<TableBodyProps<T>, 'className' | 'style'>) {
  return (
    <AriaTableBody
      {...props}
      className="divide-y divide-zinc-200 data-empty:text-center data-empty:text-zinc-600 dark:divide-zinc-800 dark:data-empty:text-zinc-400 [&[data-empty]_td]:p-8"
    />
  );
}

export function Row<T extends object>(props: Omit<RowProps<T>, 'className' | 'style'>) {
  return <AriaRow {...props} className={focusRing} />;
}

export function Cell(props: Omit<CellProps, 'className' | 'style'>) {
  return <AriaCell {...props} className={`px-4 py-3 whitespace-nowrap ${focusRing}`} />;
}
