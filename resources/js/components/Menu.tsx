import { Link as InertiaLink, type InertiaLinkProps } from '@inertiajs/react';
import type { ReactNode } from 'react';
import {
  Menu as AriaMenu,
  MenuItem as AriaMenuItem,
  type MenuItemProps as AriaMenuItemProps,
  MenuSection as AriaMenuSection,
  Button,
  Header,
  MenuTrigger,
  Popover,
  Separator,
} from 'react-aria-components';

interface MenuProps {
  /** Names the button for assistive technology: it only shows an icon. */
  label: string;
  children: ReactNode;
}

/** A button that opens a list of links and actions. */
export function Menu({ label, children }: MenuProps) {
  return (
    <MenuTrigger>
      <Button
        aria-label={label}
        className="inline-flex size-9 shrink-0 items-center justify-center rounded-md border border-zinc-300 text-zinc-900 outline-offset-2 outline-zinc-900 transition-colors data-focus-visible:outline-2 data-hovered:bg-zinc-100 data-pressed:bg-zinc-200 dark:border-zinc-700 dark:text-zinc-100 dark:outline-zinc-100 dark:data-hovered:bg-zinc-800 dark:data-pressed:bg-zinc-700"
      >
        <svg aria-hidden viewBox="0 0 16 16" className="size-4 fill-none stroke-current stroke-2">
          <path d="M2 4h12M2 8h12M2 12h12" strokeLinecap="round" />
        </svg>
      </Button>
      <Popover
        placement="bottom start"
        className="min-w-48 rounded-md border border-zinc-200 bg-white p-1 shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
      >
        <AriaMenu className="outline-none">{children}</AriaMenu>
      </Popover>
    </MenuTrigger>
  );
}

/** Leads to a page when given an `href`, and otherwise does what `onAction` says. */
export function MenuItem(props: Omit<AriaMenuItemProps, 'className' | 'style' | 'render'>) {
  return (
    <AriaMenuItem
      {...props}
      className="block cursor-default rounded px-3 py-1.5 text-sm text-zinc-900 outline-none data-focused:bg-zinc-100 dark:text-zinc-100 dark:data-focused:bg-zinc-800"
      // Inertia types its handlers for any element, where React Aria's are specific to the anchor...
      render={(domProps) =>
        'href' in domProps ? <InertiaLink {...(domProps as InertiaLinkProps)} /> : <div {...domProps} />
      }
    />
  );
}

/** A group of items under a title that says what they have in common. */
export function MenuSection({ title, children }: { title: string; children: ReactNode }) {
  return (
    <AriaMenuSection>
      <Header className="max-w-64 truncate px-3 py-1.5 text-xs text-zinc-500 dark:text-zinc-400">{title}</Header>
      {children}
    </AriaMenuSection>
  );
}

export function MenuSeparator() {
  return <Separator className="my-1 border-t border-zinc-200 dark:border-zinc-800" />;
}
