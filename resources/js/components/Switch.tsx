import type { ReactNode } from 'react';
import { FieldError, SwitchButton, SwitchField, type SwitchFieldProps, Text } from 'react-aria-components';

export interface SwitchProps extends Omit<SwitchFieldProps, 'className' | 'children'> {
  children: ReactNode;
  /** Said under the switch: what it does, or why it can't be changed. */
  description?: ReactNode;
  /** What is wrong with it, shown while `isInvalid` is set. */
  errorMessage?: string;
}

/** A setting that is on or off. Disabled, it still shows which. */
export function Switch({ children, description, errorMessage, ...props }: SwitchProps) {
  return (
    <SwitchField validationBehavior="aria" {...props} className="flex flex-col gap-1.5">
      <SwitchButton className="group relative flex items-center gap-2 text-sm text-fg data-disabled:text-fg-muted">
        <span className="flex h-5 w-9 shrink-0 items-center rounded-full border border-field-line bg-field px-0.5 outline-offset-2 outline-focus transition-colors group-data-disabled:opacity-60 group-data-focus-visible:outline-2 group-data-selected:border-primary group-data-selected:bg-primary">
          <span className="size-3.5 rounded-full bg-fg-muted transition-transform group-data-selected:translate-x-4 group-data-selected:bg-primary-fg" />
        </span>
        {children}
      </SwitchButton>
      {description && (
        <Text slot="description" className="text-sm text-fg-subtle">
          {description}
        </Text>
      )}
      <FieldError className="text-sm text-error">{errorMessage}</FieldError>
    </SwitchField>
  );
}
