import { Form as InertiaForm } from '@inertiajs/react';
import type { ComponentProps, ReactNode } from 'react';
import { FormValidationContext } from 'react-aria-components';

export interface FormProps extends Omit<ComponentProps<typeof InertiaForm>, 'children' | 'className'> {
  children: ReactNode | ((state: { processing: boolean }) => ReactNode);
  className?: string;
}

/** An Inertia form that hands the server's validation errors to the React Aria fields inside it. */
export function Form({ children, ...props }: FormProps) {
  return (
    <InertiaForm {...props}>
      {({ errors, processing }) => (
        <FormValidationContext.Provider value={errors}>
          {typeof children === 'function' ? children({ processing }) : children}
        </FormValidationContext.Provider>
      )}
    </InertiaForm>
  );
}
