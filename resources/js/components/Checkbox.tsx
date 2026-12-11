import type { ReactNode } from 'react';
import { Checkbox as AriaCheckbox, type CheckboxProps as AriaCheckboxProps } from 'react-aria-components';

export interface CheckboxProps extends Omit<AriaCheckboxProps, 'className' | 'children'> {
  children: ReactNode;
}

export function Checkbox({ children, ...props }: CheckboxProps) {
  return (
    <AriaCheckbox {...props} className="group flex items-center gap-2 text-sm text-fg">
      <span className="flex size-4 shrink-0 items-center justify-center rounded-sm border border-field-line bg-field outline-offset-2 outline-focus group-data-focus-visible:outline-2 group-data-selected:border-primary group-data-selected:bg-primary">
        <svg
          aria-hidden
          viewBox="0 0 16 16"
          className="hidden size-3 fill-none stroke-primary-fg stroke-2 group-data-selected:block"
        >
          <path d="m3.5 8.5 3 3 6-7" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </span>
      {children}
    </AriaCheckbox>
  );
}
