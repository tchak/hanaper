import type { ReactNode } from 'react';
import {
  CheckboxGroup as AriaCheckboxGroup,
  type CheckboxGroupProps as AriaCheckboxGroupProps,
  CheckboxButton,
  CheckboxField,
  FieldError,
  Label,
  Text,
} from 'react-aria-components';

import { FieldLabel } from './FieldLabel';

export interface CheckboxGroupProps extends Omit<AriaCheckboxGroupProps, 'className' | 'children'> {
  label: string;
  description?: string;
  /** What is wrong with what is picked, shown while `isInvalid` is set. */
  errorMessage?: string;
  children: ReactNode;
}

/** Any number of options, each with a checkbox. */
export function CheckboxGroup({ label, description, errorMessage, children, ...props }: CheckboxGroupProps) {
  return (
    <AriaCheckboxGroup validationBehavior="aria" {...props} className="flex flex-col gap-2">
      <Label className="text-sm font-medium text-fg">
        <FieldLabel label={label} isRequired={props.isRequired} />
      </Label>
      {description && (
        <Text slot="description" className="text-sm text-fg-subtle">
          {description}
        </Text>
      )}
      {children}
      <FieldError className="text-sm text-error">{errorMessage}</FieldError>
    </AriaCheckboxGroup>
  );
}

export function Checkbox({ value, children }: { value: string; children: ReactNode }) {
  return (
    <CheckboxField value={value} className="flex">
      <CheckboxButton className="group flex items-center gap-2 text-sm text-fg data-disabled:text-fg-muted">
        <span className="flex size-4 shrink-0 items-center justify-center rounded-xs border border-field-line bg-field outline-offset-2 outline-focus group-data-focus-visible:outline-2 group-data-selected:border-primary group-data-selected:bg-primary">
          <svg
            aria-hidden
            viewBox="0 0 16 16"
            className="hidden size-3 fill-none stroke-primary-fg stroke-2 group-data-selected:block"
          >
            <path d="m3.5 8.5 3 3 6-7" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </span>
        {children}
      </CheckboxButton>
    </CheckboxField>
  );
}
