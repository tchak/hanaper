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

type MenuProps = { children: ReactNode } & (
  | {
      /** Names the button for assistive technology: it only shows the three lines of a menu. */
      label: string;
      trigger?: undefined;
    }
  | {
      /** The button that opens the menu, in place of the one with three lines. */
      trigger: ReactNode;
      label?: undefined;
    }
);

/** A button that opens a list of links and actions. */
export function Menu({ label, trigger, children }: MenuProps) {
  return (
    <MenuTrigger>
      {trigger ?? (
        <Button
          aria-label={label}
          className="inline-flex size-9 shrink-0 items-center justify-center rounded-control border border-secondary-line text-secondary-fg outline-offset-2 outline-focus transition-colors data-focus-visible:outline-2 data-hovered:bg-subtle data-pressed:bg-subtle-strong"
        >
          <svg aria-hidden viewBox="0 0 16 16" className="size-4 fill-none stroke-current stroke-2">
            <path d="M2 4h12M2 8h12M2 12h12" strokeLinecap="round" />
          </svg>
        </Button>
      )}
      <Popover
        placement="bottom start"
        className="min-w-48 rounded-control border border-line bg-surface p-1 shadow-lg"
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
      className="block cursor-default rounded-item px-3 py-1.5 text-sm text-fg outline-none data-focused:bg-subtle"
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
      <Header className="max-w-64 truncate px-3 py-1.5 text-xs text-fg-subtle">{title}</Header>
      {children}
    </AriaMenuSection>
  );
}

export function MenuSeparator() {
  return <Separator className="my-1 border-t border-line" />;
}
