import { Trans } from '@lingui/react/macro';
import type { ReactNode } from 'react';
import {
  Tab as AriaTab,
  TabList as AriaTabList,
  TabPanel as AriaTabPanel,
  Tabs as AriaTabs,
  type TabsProps as AriaTabsProps,
} from 'react-aria-components';

/** Panels that share a place on the page, one shown at a time. */
export function Tabs(props: Omit<AriaTabsProps, 'className'>) {
  return <AriaTabs {...props} className="flex flex-col gap-4" />;
}

interface TabListProps {
  label: string;
  /** Leaves the list out of sight while there is a single tab, whose panel then looks like any content. */
  isHidden?: boolean;
  /** What follows the last tab without being one, such as a button that adds a tab. */
  end?: ReactNode;
  children: ReactNode;
}

export function TabList({ label, isHidden = false, end, children }: TabListProps) {
  return (
    <div className={isHidden ? 'hidden' : 'flex items-end gap-2 border-b border-line'}>
      <AriaTabList aria-label={label} className="flex min-w-0 flex-wrap gap-x-4">
        {children}
      </AriaTabList>
      {end && <div className="pb-1">{end}</div>}
    </div>
  );
}

interface TabProps {
  id: string;
  /** Marks the tab whose panel holds a field to correct. */
  isInvalid?: boolean;
  children: ReactNode;
}

export function Tab({ id, isInvalid = false, children }: TabProps) {
  return (
    <AriaTab
      id={id}
      className="-mb-px flex cursor-default items-center gap-1.5 border-b-2 border-transparent px-1 pb-3 text-sm font-medium text-fg-muted outline-offset-2 outline-focus data-focus-visible:outline-2 data-hovered:text-fg data-selected:border-primary data-selected:text-primary"
    >
      {children}
      {isInvalid && (
        <>
          <span aria-hidden className="size-1.5 rounded-full bg-error" />
          <span className="sr-only">
            {' '}
            <Trans comment="After the title of a tab, for screen readers, when something in it has to be corrected">
              (to correct)
            </Trans>
          </span>
        </>
      )}
    </AriaTab>
  );
}

export function TabPanel({ id, children }: { id: string; children: ReactNode }) {
  return (
    <AriaTabPanel id={id} className="flex flex-col gap-4 outline-offset-2 outline-focus data-focus-visible:outline-2">
      {children}
    </AriaTabPanel>
  );
}
