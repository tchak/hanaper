import {
  Select as AriaSelect,
  type SelectProps as AriaSelectProps,
  Button,
  FieldError,
  Label,
  ListBox,
  ListBoxItem,
  Popover,
  SelectValue,
} from 'react-aria-components';

export interface SelectOption {
  id: string;
  name: string;
}

export interface SelectProps extends Omit<AriaSelectProps<SelectOption>, 'className' | 'children'> {
  label: string;
  options: SelectOption[];
}

export function Select({ label, options, ...props }: SelectProps) {
  return (
    <AriaSelect validationBehavior="aria" {...props} className="group flex flex-col gap-1.5">
      <Label className="text-sm font-medium text-zinc-900 dark:text-zinc-100">{label}</Label>
      <Button className="flex items-center justify-between gap-4 rounded-md border border-zinc-300 bg-white px-3 py-2 text-left text-sm text-zinc-900 outline-offset-0 outline-zinc-900 group-data-invalid:border-red-600 data-focus-visible:outline-2 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 dark:outline-zinc-100 dark:group-data-invalid:border-red-400">
        <SelectValue className="data-placeholder:text-zinc-500 dark:data-placeholder:text-zinc-400" />
        <svg aria-hidden viewBox="0 0 16 16" className="size-4 fill-none stroke-current stroke-2">
          <path d="m4 6 4 4 4-4" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </Button>
      <FieldError className="text-sm text-red-600 dark:text-red-400" />
      <Popover className="min-w-(--trigger-width) rounded-md border border-zinc-200 bg-white p-1 shadow-lg dark:border-zinc-700 dark:bg-zinc-900">
        <ListBox items={options} className="max-h-60 overflow-auto outline-none">
          {(option) => (
            <ListBoxItem
              id={option.id}
              className="cursor-default rounded px-3 py-1.5 text-sm text-zinc-900 outline-none data-focused:bg-zinc-100 data-selected:font-medium dark:text-zinc-100 dark:data-focused:bg-zinc-800"
            >
              {option.name}
            </ListBoxItem>
          )}
        </ListBox>
      </Popover>
    </AriaSelect>
  );
}
