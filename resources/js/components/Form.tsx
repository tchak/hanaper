import { Form as InertiaForm, type useFormContext } from '@inertiajs/react';
import { Trans } from '@lingui/react/macro';
import { type ComponentProps, type FormEvent, type ReactNode, useRef, useState } from 'react';
import { FormValidationContext } from 'react-aria-components';

import { useIdentityConfirmation } from './ConfirmIdentity';

export interface FormProps extends Omit<
  ComponentProps<typeof InertiaForm>,
  'children' | 'className' | 'onInput' | 'ref'
> {
  /** The errors are for what the server refuses that isn't a field's: a field shows its own. */
  children: ReactNode | ((state: { processing: boolean; errors: Partial<Record<string, string>> }) => ReactNode);
  className?: string;
  /** Has the user confirm it is them before the form is sent, unless they did a moment ago. */
  confirmsIdentity?: boolean;
}

/** What an Inertia form gives through its ref: its state, and what changes it. */
type FormRef = NonNullable<ReturnType<typeof useFormContext<Record<string, string>>>>;

/** An Inertia form that hands the server's validation errors to the React Aria fields inside it. */
export function Form({ children, onBefore, confirmsIdentity = false, ...props }: FormProps) {
  const form = useRef<FormRef>(null);
  const { ensureConfirmed, dialog } = useIdentityConfirmation();
  // Set while the form is sent again once the user has confirmed it is them.
  const isConfirmed = useRef(false);
  // Set while the server is asked whether they did, and while they do: the form isn't being sent yet.
  const isConfirming = useRef(false);
  const [hasFailedToConfirm, setFailedToConfirm] = useState(false);

  // A field's error goes as soon as the field is edited. React Aria would keep it until the field
  // loses focus, and removing it then moves the submit button from under the click that took the focus.
  function clearError(event: FormEvent<HTMLFormElement>) {
    const { name } = event.target as HTMLInputElement;

    if (name && form.current?.errors[name]) form.current.clearErrors(name);
  }

  // The button is out of use while the form is sent, but Enter still submits a form that has a single text field.
  const sendOnce: FormProps['onBefore'] = (visit) => {
    if (form.current?.processing) return false;

    if (confirmsIdentity && !isConfirmed.current) {
      if (!isConfirming.current) void confirmThenSend();
      return false;
    }

    isConfirmed.current = false;

    return onBefore?.(visit);
  };

  async function confirmThenSend() {
    isConfirming.current = true;
    setFailedToConfirm(false);

    try {
      if (!(await ensureConfirmed())) return;
    } catch {
      setFailedToConfirm(true);
      return;
    } finally {
      isConfirming.current = false;
    }

    isConfirmed.current = true;
    form.current?.submit();
  }

  return (
    <>
      {/* `useLiveCheck` does the waiting: Inertia forgets a check that waits whenever the form renders. */}
      <InertiaForm validationTimeout={0} {...props} ref={form} onInput={clearError} onBefore={sendOnce}>
        {({ errors, processing }) => (
          <FormValidationContext.Provider value={errors}>
            {typeof children === 'function' ? children({ processing, errors }) : children}
          </FormValidationContext.Provider>
        )}
      </InertiaForm>
      {hasFailedToConfirm && (
        <p role="alert" className="text-sm text-error">
          <Trans>We couldn't check that it's you. Try again.</Trans>
        </p>
      )}
      {dialog}
    </>
  );
}
