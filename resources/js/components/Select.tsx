import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import {
  Select as AriaSelect,
  type SelectProps as AriaSelectProps,
  Button,
  Collection,
  FieldError,
  Header,
  Label,
  ListBox,
  ListBoxItem,
  ListBoxSection,
  Popover,
  SelectValue,
  Text,
} from 'react-aria-components';

export interface SelectOption {
  id: string;
  name: string;
  /** Shown before the name, in the list and once the option is picked. */
  icon?: LucideIcon;
}

/** Options that go together, under a heading that says what they have in common. */
export interface SelectSection {
  id: string;
  title: string;
  options: SelectOption[];
}

export interface SelectProps extends Omit<AriaSelectProps<SelectOption | SelectSection>, 'className' | 'children'> {
  label: string;
  options: (SelectOption | SelectSection)[];
  description?: ReactNode;
}

export function Select({ label, options, description, ...props }: SelectProps) {
  return (
    <AriaSelect validationBehavior="aria" {...props} className="group flex flex-col gap-1.5">
      <Label className="text-sm font-medium text-fg">{label}</Label>
      <Button className="flex items-center justify-between gap-4 rounded-field border-(length:--field-border-width) border-b-(length:--field-border-bottom-width) border-field-line bg-field px-3 py-2 text-left text-sm text-fg outline-offset-0 outline-focus group-data-invalid:border-error data-focus-visible:outline-2">
        <SelectValue className="flex items-center gap-2 data-placeholder:text-fg-subtle" />
        <svg aria-hidden viewBox="0 0 16 16" className="size-4 fill-none stroke-current stroke-2">
          <path d="m4 6 4 4 4-4" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </Button>
      {description && (
        <Text slot="description" className="text-sm text-fg-subtle">
          {description}
        </Text>
      )}
      <FieldError className="text-sm text-error" />
      <Popover className="min-w-(--trigger-width) rounded-control border border-line bg-surface p-1 shadow-lg">
        <ListBox items={options} className="max-h-60 overflow-auto outline-none">
          {(option) =>
            'options' in option ? (
              <ListBoxSection id={option.id}>
                <Header className="px-3 pt-2 pb-1 text-xs font-medium tracking-wide text-fg-subtle uppercase">
                  {option.title}
                </Header>
                <Collection items={option.options}>{(item) => <Option {...item} />}</Collection>
              </ListBoxSection>
            ) : (
              <Option {...option} />
            )
          }
        </ListBox>
      </Popover>
    </AriaSelect>
  );
}

function Option({ id, name, icon: Icon }: SelectOption) {
  return (
    <ListBoxItem
      id={id}
      textValue={name}
      className="flex cursor-default items-center gap-2 rounded-item px-3 py-1.5 text-sm text-fg outline-none data-focused:bg-subtle data-selected:font-medium"
    >
      {Icon && <Icon aria-hidden className="size-4 shrink-0 text-fg-muted" />}
      {name}
    </ListBoxItem>
  );
}
