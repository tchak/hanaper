import type { ReactNode } from 'react';

export function List({ children }: { children: ReactNode }) {
  return <ul className="divide-y divide-line rounded-box border border-line bg-surface">{children}</ul>;
}

/**
 * A row with its content on the left and, when there is one, its action on the right. The action goes under content
 * that leaves it no room, unless the row is `nowrap`: its content then has to make do with the room that is left.
 */
export function ListItem({ nowrap = false, children }: { nowrap?: boolean; children: ReactNode }) {
  return (
    <li className={`flex items-center justify-between gap-x-4 gap-y-2 px-4 py-3 ${nowrap ? '' : 'flex-wrap'}`}>
      {children}
    </li>
  );
}

/** What a list shows in its place while it has nothing to list. */
export function EmptyList({ children }: { children: ReactNode }) {
  return (
    <p className="rounded-box border border-dashed border-line-strong p-8 text-center text-sm text-fg-muted">
      {children}
    </p>
  );
}
