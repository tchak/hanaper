import type { ReactNode } from 'react';
import {
  Radio as AriaRadio,
  RadioGroup as AriaRadioGroup,
  type RadioGroupProps as AriaRadioGroupProps,
  Label,
} from 'react-aria-components';

export interface RadioGroupProps extends Omit<AriaRadioGroupProps, 'className' | 'children'> {
  label: string;
  children: ReactNode;
}

export function RadioGroup({ label, children, ...props }: RadioGroupProps) {
  return (
    <AriaRadioGroup {...props} className="flex flex-col gap-2">
      <Label className="text-sm font-medium text-fg">{label}</Label>
      {children}
    </AriaRadioGroup>
  );
}

export function Radio({ value, children }: { value: string; children: ReactNode }) {
  return (
    <AriaRadio value={value} className="group flex items-center gap-2 text-sm text-fg">
      <span className="flex size-4 shrink-0 items-center justify-center rounded-full border border-field-line bg-field outline-offset-2 outline-focus group-data-focus-visible:outline-2 group-data-selected:border-primary">
        <span className="hidden size-2 rounded-full bg-primary group-data-selected:block" />
      </span>
      {children}
    </AriaRadio>
  );
}
