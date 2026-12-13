import { useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';
import { Dialog, DialogTrigger, Popover } from 'react-aria-components';

import { Button } from '../Button';
import { Form, type FormProps } from '../Form';
import { TextField } from '../TextField';

interface Props extends Pick<FormProps, 'action' | 'method'> {
  /** The button that opens the form. */
  trigger: ReactNode;
  /** Names the form for assistive technology: it only shows the field and its button. */
  title: string;
  /** What the view is called so far, when it is being renamed. */
  name?: string;
  submitLabel: string;
}

/** A button that opens, right under it, the form that names a view: a new one, or one being renamed. */
export function ViewNamePopover({ trigger, title, name, submitLabel, action, method }: Props) {
  const { t } = useLingui();

  return (
    <DialogTrigger>
      {trigger}
      <Popover placement="bottom start" className="w-72 rounded-box border border-line bg-surface p-4 shadow-lg">
        <Dialog aria-label={title} className="outline-none">
          {({ close }) => (
            <Form
              action={action}
              method={method}
              options={{ preserveScroll: true }}
              onSuccess={close}
              className="flex flex-col gap-3"
            >
              {({ processing }) => (
                <>
                  <TextField
                    name="name"
                    label={t({
                      comment:
                        "Label of the field for what a reviewer calls one of their views of a repository's applications table",
                      message: 'Name',
                    })}
                    defaultValue={name}
                    maxLength={50}
                    isRequired
                    autoFocus
                  />
                  <Button type="submit" isPending={processing}>
                    {submitLabel}
                  </Button>
                </>
              )}
            </Form>
          )}
        </Dialog>
      </Popover>
    </DialogTrigger>
  );
}
