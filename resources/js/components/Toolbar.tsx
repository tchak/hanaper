import type { ReactNode } from 'react';
import { Toolbar as AriaToolbar } from 'react-aria-components';

interface Props {
  /** Names what the controls act on, for assistive technology. */
  label: string;
  children: ReactNode;
}

/** A row of controls that act on what is under it. The arrow keys move between them. */
export function Toolbar({ label, children }: Props) {
  return (
    <AriaToolbar aria-label={label} className="flex flex-wrap items-center gap-2">
      {children}
    </AriaToolbar>
  );
}
