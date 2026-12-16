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
  children: ReactNode;
}

export function TabList({ label, isHidden = false, children }: TabListProps) {
  return (
    <AriaTabList aria-label={label} className={isHidden ? 'hidden' : 'flex gap-4 border-b border-line'}>
      {children}
    </AriaTabList>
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
      {isInvalid && <span aria-hidden className="size-1.5 rounded-full bg-error" />}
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
