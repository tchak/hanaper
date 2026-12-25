import { Link as InertiaLink, type InertiaLinkProps } from '@inertiajs/react';
import { useLingui } from '@lingui/react/macro';
import { Check } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import {
  Menu as AriaMenu,
  MenuItem as AriaMenuItem,
  type MenuItemProps as AriaMenuItemProps,
  type MenuProps as AriaMenuProps,
  MenuSection as AriaMenuSection,
  Button,
  Autocomplete,
  Header,
  Input,
  MenuTrigger,
  Popover,
  SearchField,
  Separator,
  useFilter,
} from 'react-aria-components';
import { fieldBox } from './styles';

/** What makes the items of a menu ones to pick, each by its `id`, rather than things to do. */
type Selection = Pick<AriaMenuProps<object>, 'selectionMode' | 'selectedKeys' | 'disabledKeys' | 'onSelectionChange'>;

type MenuProps = {
  children: ReactNode;
  /** What the menu says when it has no items. */
  empty?: ReactNode;
  /** Puts a field above the items that keeps those whose text has what is typed in it. */
  search?: {
    /** Names the field for assistive technology. */
    label: string;
    /** What the menu says when no item has what is typed. */
    notFound: ReactNode;
  };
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
export function Menu({ label, attention = false, trigger, children, empty, search, ...selection }: MenuProps) {
  const { t } = useLingui();
  const { contains } = useFilter({ sensitivity: 'base' });
  const [searched, setSearched] = useState('');

  const menu = (
    // Picking several items takes several clicks, so the menu stays open for them.
    <AriaMenu
      {...selection}
      shouldCloseOnSelect={selection.selectionMode === 'multiple' ? false : undefined}
      renderEmptyState={() => (
        <div className="px-3 py-1.5 text-sm text-fg-muted">{searched === '' ? empty : search?.notFound}</div>
      )}
      className="min-h-0 overflow-auto outline-none"
    >
      {children}
    </AriaMenu>
  );

  return (
    // It opens again on all its items.
    <MenuTrigger onOpenChange={(isOpen) => isOpen || setSearched('')}>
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
        className="flex min-w-48 flex-col rounded-control border border-line bg-surface p-1 shadow-lg"
      >
        {search ? (
          <Autocomplete filter={contains} inputValue={searched} onInputChange={setSearched}>
            <SearchField autoFocus aria-label={search.label} className="p-1">
              <Input
                placeholder={t({
                  comment: 'Placeholder of the field that searches the items of a menu',
                  message: 'Search…',
                })}
                className={`${fieldBox} w-full px-3 py-1.5 text-sm text-fg data-focused:outline-2 [&::-webkit-search-cancel-button]:hidden`}
              />
            </SearchField>
            {menu}
          </Autocomplete>
        ) : (
          menu
        )}
      </Popover>
    </MenuTrigger>
  );
}

interface MenuItemProps extends Omit<AriaMenuItemProps, 'className' | 'style' | 'render' | 'children'> {
  children: ReactNode;
  /** Whether the `href` is that of a file, which the browser saves, rather than of a page. */
  isFile?: boolean;
}

/**
 * Leads to a page when given an `href`, and otherwise does what `onAction` says. In a menu of items to pick, it
 * is ticked once picked.
 */
export function MenuItem({ children, isFile = false, ...props }: MenuItemProps) {
  return (
    <AriaMenuItem
      {...props}
      className="group flex cursor-default items-center gap-2 rounded-item px-3 py-1.5 text-sm text-fg outline-none data-disabled:text-fg-subtle data-focused:bg-subtle"
      // Inertia types its handlers for any element, where React Aria's are specific to the anchor...
      render={(domProps) => {
        if (!('href' in domProps)) return <div {...domProps} />;

        // It has no `download`: when the server sends a page instead, to say what went wrong, it is to be shown.
        return isFile ? <a {...domProps} /> : <InertiaLink {...(domProps as InertiaLinkProps)} />;
      }}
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
