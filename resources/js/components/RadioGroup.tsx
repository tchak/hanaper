import type { ReactNode } from 'react';
import {
  Radio as AriaRadio,
  RadioGroup as AriaRadioGroup,
  type RadioGroupProps as AriaRadioGroupProps,
  FieldError,
  Label,
  Text,
} from 'react-aria-components';

import { FieldLabel } from './FieldLabel';

export interface RadioGroupProps extends Omit<AriaRadioGroupProps, 'className' | 'children'> {
  label: string;
  description?: string;
  /** What is wrong with what is picked, shown while `isInvalid` is set. */
  errorMessage?: string;
  children: ReactNode;
}

export function RadioGroup({ label, description, errorMessage, children, ...props }: RadioGroupProps) {
  return (
    <AriaRadioGroup validationBehavior="aria" {...props} className="flex flex-col gap-2">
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
    </AriaRadioGroup>
  );
}

export function Radio({ value, isDisabled, children }: { value: string; isDisabled?: boolean; children: ReactNode }) {
  return (
    <AriaRadio
      value={value}
      isDisabled={isDisabled}
      className="group flex items-center gap-2 text-sm text-fg data-disabled:text-fg-muted"
    >
      <span className="flex size-4 shrink-0 items-center justify-center rounded-full border border-field-line bg-field outline-offset-2 outline-focus group-data-focus-visible:outline-2 group-data-selected:border-primary">
        <span className="hidden size-2 rounded-full bg-primary group-data-selected:block" />
      </span>
      {children}
    </AriaRadio>
  );
}
