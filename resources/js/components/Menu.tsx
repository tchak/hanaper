import { Link as InertiaLink, type InertiaLinkProps } from '@inertiajs/react';
import { Check } from 'lucide-react';
import type { ReactNode } from 'react';
import {
  Menu as AriaMenu,
  MenuItem as AriaMenuItem,
  type MenuItemProps as AriaMenuItemProps,
  type MenuProps as AriaMenuProps,
  MenuSection as AriaMenuSection,
  Button,
  Header,
  MenuTrigger,
  Popover,
  Separator,
} from 'react-aria-components';

/** What makes the items of a menu ones to pick, each by its `id`, rather than things to do. */
type Selection = Pick<AriaMenuProps<object>, 'selectionMode' | 'selectedKeys' | 'disabledKeys' | 'onSelectionChange'>;

type MenuProps = {
  children: ReactNode;
  /** What the menu says when it has no items. */
  empty?: ReactNode;
} & Selection &
  (
    | {
        /** Names the button for assistive technology: it only shows the three lines of a menu. */
        label: string;
        /** Marks the button with a dot, for something in the menu that waits for the user. Say what in `label`. */
        attention?: boolean;
        trigger?: undefined;
      }
    | {
        /** The button that opens the menu, in place of the one with three lines. */
        trigger: ReactNode;
        label?: undefined;
        attention?: undefined;
      }
  );

/** A button that opens a list of links and actions, or of items to pick. */
export function Menu({ label, attention = false, trigger, children, empty, ...selection }: MenuProps) {
  return (
    <MenuTrigger>
      {trigger ?? (
        <Button
          aria-label={label}
          className="relative inline-flex size-9 shrink-0 items-center justify-center rounded-control border border-secondary-line text-secondary-fg outline-offset-2 outline-focus transition-colors data-focus-visible:outline-2 data-hovered:bg-subtle data-pressed:bg-subtle-strong"
        >
          <svg aria-hidden viewBox="0 0 16 16" className="size-4 fill-none stroke-current stroke-2">
            <path d="M2 4h12M2 8h12M2 12h12" strokeLinecap="round" />
          </svg>
          {attention && (
            <span
              aria-hidden
              className="absolute -top-1 -right-1 size-2.5 rounded-full bg-primary ring-2 ring-surface"
            />
          )}
        </Button>
      )}
      <Popover
        placement="bottom start"
        className="min-w-48 overflow-auto rounded-control border border-line bg-surface p-1 shadow-lg"
      >
        {/* Picking several items takes several clicks, so the menu stays open for them. */}
        <AriaMenu
          {...selection}
          shouldCloseOnSelect={selection.selectionMode === 'multiple' ? false : undefined}
          renderEmptyState={() => <div className="px-3 py-1.5 text-sm text-fg-muted">{empty}</div>}
          className="outline-none"
        >
          {children}
        </AriaMenu>
      </Popover>
    </MenuTrigger>
  );
}

interface MenuItemProps extends Omit<AriaMenuItemProps, 'className' | 'style' | 'render' | 'children'> {
  children: ReactNode;
}

/**
 * Leads to a page when given an `href`, and otherwise does what `onAction` says. In a menu of items to pick, it
 * is ticked once picked.
 */
export function MenuItem({ children, ...props }: MenuItemProps) {
  return (
    <AriaMenuItem
      {...props}
      className="group flex cursor-default items-center gap-2 rounded-item px-3 py-1.5 text-sm text-fg outline-none data-disabled:text-fg-subtle data-focused:bg-subtle"
      // Inertia types its handlers for any element, where React Aria's are specific to the anchor...
      render={(domProps) =>
        'href' in domProps ? <InertiaLink {...(domProps as InertiaLinkProps)} /> : <div {...domProps} />
      }
    >
      {({ selectionMode }) => (
        <>
          {selectionMode !== 'none' && (
            <Check aria-hidden className="size-4 shrink-0 opacity-0 group-data-selected:opacity-100" />
          )}
          {children}
        </>
      )}
    </AriaMenuItem>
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
