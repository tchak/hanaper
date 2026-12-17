import { Form as InertiaForm, type useFormContext } from '@inertiajs/react';
import { type ComponentProps, type FormEvent, type ReactNode, useRef } from 'react';
import { FormValidationContext } from 'react-aria-components';

export interface FormProps extends Omit<ComponentProps<typeof InertiaForm>, 'children' | 'className'> {
  /** The errors are for what the server refuses that isn't a field's: a field shows its own. */
  children: ReactNode | ((state: { processing: boolean; errors: Partial<Record<string, string>> }) => ReactNode);
  className?: string;
}

/** What an Inertia form gives through its ref: its state, and what changes it. */
type FormRef = NonNullable<ReturnType<typeof useFormContext<Record<string, string>>>>;

/** An Inertia form that hands the server's validation errors to the React Aria fields inside it. */
export function Form({ children, onBefore, ...props }: FormProps) {
  const form = useRef<FormRef>(null);

  // A field's error goes as soon as the field is edited. React Aria would keep it until the field
  // loses focus, and removing it then moves the submit button from under the click that took the focus.
  function clearError(event: FormEvent<HTMLFormElement>) {
    const { name } = event.target as HTMLInputElement;

    if (name && form.current?.errors[name]) form.current.clearErrors(name);
  }

  // The button is out of use while the form is sent, but Enter still submits a form that has a single text field.
  const sendOnce: FormProps['onBefore'] = (visit) => (form.current?.processing ? false : onBefore?.(visit));

  return (
    // `useLiveCheck` does the waiting: Inertia forgets a check that waits whenever the form renders.
    <InertiaForm validationTimeout={0} {...props} ref={form} onInput={clearError} onBefore={sendOnce}>
      {({ errors, processing }) => (
        <FormValidationContext.Provider value={errors}>
          {typeof children === 'function' ? children({ processing, errors }) : children}
        </FormValidationContext.Provider>
      )}
    </InertiaForm>
  );
}
