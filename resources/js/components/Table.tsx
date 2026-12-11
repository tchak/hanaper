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

const focusRing = '-outline-offset-2 outline-focus data-focus-visible:outline-2';

/** A table of records, one per row. Give it an `aria-label`, and mark the column that names a row with `isRowHeader`. */
export function Table(props: Omit<TableProps, 'className' | 'style'>) {
  return (
    <div className="overflow-x-auto rounded-box border border-line bg-surface">
      <AriaTable {...props} className="w-full border-collapse text-left text-sm" />
    </div>
  );
}

export function Column(props: Omit<ColumnProps, 'className' | 'style'>) {
  return (
    <AriaColumn
      {...props}
      className={`border-b border-line px-4 py-3 font-medium whitespace-nowrap text-fg-muted ${focusRing}`}
    />
  );
}

/** Pass `renderEmptyState` to say what the table has nothing of while it has no rows. */
export function TableBody<T extends object>(props: Omit<TableBodyProps<T>, 'className' | 'style'>) {
  return (
    <AriaTableBody
      {...props}
      className="divide-y divide-line data-empty:text-center data-empty:text-fg-muted [&[data-empty]_td]:p-8"
    />
  );
}

export function Row<T extends object>(props: Omit<RowProps<T>, 'className' | 'style'>) {
  return <AriaRow {...props} className={focusRing} />;
}

export function Cell(props: Omit<CellProps, 'className' | 'style'>) {
  return <AriaCell {...props} className={`px-4 py-3 whitespace-nowrap ${focusRing}`} />;
}
