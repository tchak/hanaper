import { Trans, useLingui } from '@lingui/react/macro';
import { Check } from 'lucide-react';
import type { ReactNode } from 'react';
import {
  Select as AriaSelect,
  Autocomplete,
  Button,
  FieldError,
  Input,
  type Key,
  Label,
  ListBox,
  ListBoxItem,
  Popover,
  SearchField,
  SelectValue,
  Text,
} from 'react-aria-components';

import { FieldLabel } from './FieldLabel';
import type { SelectOption } from './Select';

interface Props {
  label: string;
  selectionMode: 'single' | 'multiple';
  /** The ids of the options that are picked. */
  value: string[];
  /** Takes the ids of the options that are picked from now on, with the options, for those that were just picked. */
  onChange: (value: string[], picked: SelectOption[]) => void;
  /** What the search found, which is what there is to pick from. */
  options: SelectOption[];
  /** The options that are picked: the search may not find them, and they still have to be told. */
  picked: SelectOption[];
  search: string;
  onSearchChange: (search: string) => void;
  /** Whether what the search finds is yet to come: the options are then those of an earlier one. */
  isSearching?: boolean;
  /** Why the search found nothing to tell of, when it failed. */
  failure?: ReactNode;
  description?: string;
  /** Whether something has to be picked: one that says it doesn't is marked as such. */
  isRequired?: boolean;
  isDisabled?: boolean;
  isInvalid?: boolean;
  /** What is wrong with what is picked, shown while `isInvalid` is set. */
  errorMessage?: string;
}

/**
 * One of the options a search finds or, with `selectionMode="multiple"`, several of them: a select for a list that is
 * too long to be shown whole, which whoever shows it searches as the user types.
 */
export function SearchSelect({
  label,
  selectionMode,
  value,
  onChange,
  options,
  picked,
  search,
  onSearchChange,
  isSearching = false,
  failure,
  description,
  isRequired,
  isDisabled,
  isInvalid,
  errorMessage,
}: Props) {
  const { t } = useLingui();
  // What is picked comes first until something is looked for, for several options to be seen, and unpicked.
  const found = new Set(options.map((option) => option.id));
  const items = search === '' ? [...picked.filter((option) => !found.has(option.id)), ...options] : options;
  const shown = new Set(items.map((item) => item.id));

  function pick(keys: Key | Key[] | null) {
    const ids = (Array.isArray(keys) ? keys : keys === null ? [] : [keys]).map(String);
    // The options the search leaves out stay picked: the list only speaks for those it shows.
    const kept = selectionMode === 'multiple' ? value.filter((id) => !shown.has(id)) : [];

    onChange(
      [...kept, ...ids.filter((id) => !kept.includes(id))],
      items.filter((item) => ids.includes(item.id)),
    );
  }

  return (
    <AriaSelect
      validationBehavior="aria"
      selectionMode={selectionMode}
      value={selectionMode === 'multiple' ? value.filter((id) => shown.has(id)) : (value[0] ?? null)}
      onChange={pick}
      onOpenChange={(isOpen) => isOpen || onSearchChange('')}
      // It doesn't open on an empty list otherwise, as before the first options come, or when they never do.
      allowsEmptyCollection={Boolean(failure) || isSearching}
      isRequired={isRequired}
      isDisabled={isDisabled}
      isInvalid={isInvalid}
      className="group flex flex-col gap-1.5"
    >
      <Label className="text-sm font-medium text-fg">
        <FieldLabel label={label} isRequired={isRequired} />
      </Label>
      <Button className="flex items-center justify-between gap-4 rounded-field border-(length:--field-border-width) border-b-(length:--field-border-bottom-width) border-field-line bg-field px-3 py-2 text-left text-sm text-fg outline-offset-0 outline-focus group-data-invalid:border-error data-focus-visible:outline-2">
        <SelectValue className="min-w-0 wrap-anywhere data-placeholder:text-fg-subtle">
          {({ defaultChildren }) =>
            // The options are told as they were picked, whether or not the list shows them.
            value.length === 0 ? defaultChildren : picked.map((option) => option.name).join(', ')
          }
        </SelectValue>
        <svg aria-hidden viewBox="0 0 16 16" className="size-4 shrink-0 fill-none stroke-current stroke-2">
          <path d="m4 6 4 4 4-4" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </Button>
      {description && (
        <Text slot="description" className="text-sm text-fg-subtle">
          {description}
        </Text>
      )}
      <FieldError className="text-sm text-error">{errorMessage}</FieldError>
      <Popover className="flex min-w-(--trigger-width) flex-col rounded-control border border-line bg-surface p-1 shadow-lg">
        <Autocomplete inputValue={search} onInputChange={onSearchChange}>
          {/* Enter would pick what an earlier search found. */}
          <div
            onKeyDownCapture={(event) => {
              if (event.key !== 'Enter' || !isSearching) return;

              event.preventDefault();
              event.stopPropagation();
            }}
          >
            <SearchField
              autoFocus
              aria-label={t({
                comment: 'Accessible name of the field that searches a long list of options to pick from',
                message: 'Search',
              })}
              className="p-1"
            >
              <Input
                placeholder={t({
                  comment: 'Placeholder of the field that searches a long list of options to pick from',
                  message: 'Search…',
                })}
                className="w-full rounded-field border-(length:--field-border-width) border-field-line bg-field px-3 py-1.5 text-sm text-fg outline-offset-0 outline-focus data-focused:outline-2 [&::-webkit-search-cancel-button]:hidden"
              />
            </SearchField>
          </div>
          {failure && <div className="px-3 py-1.5">{failure}</div>}
          <ListBox
            items={items}
            className="max-h-60 overflow-auto outline-none"
            renderEmptyState={() =>
              !failure &&
              !isSearching && (
                <p className="px-3 py-1.5 text-sm text-fg-subtle">
                  <Trans comment="Shown in a long list of options to pick from, when none has what was searched for">
                    No option found.
                  </Trans>
                </p>
              )
            }
          >
            {({ id, name }) => (
              <ListBoxItem
                id={id}
                textValue={name}
                className="flex cursor-default items-center gap-2 rounded-item px-3 py-1.5 text-sm text-fg outline-none data-focused:bg-subtle data-selected:font-medium"
              >
                {({ isSelected }) => (
                  <>
                    <span className="flex-1">{name}</span>
                    {selectionMode === 'multiple' && isSelected && <Check aria-hidden className="size-4 shrink-0" />}
                  </>
                )}
              </ListBoxItem>
            )}
          </ListBox>
        </Autocomplete>
      </Popover>
    </AriaSelect>
  );
}
