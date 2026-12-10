import { Trans } from '@lingui/react/macro';
import type { ReactNode } from 'react';
import { Dialog, DialogTrigger, Heading, Modal, ModalOverlay } from 'react-aria-components';

import { Button, type ButtonVariant } from './Button';
import { Form, type FormProps } from './Form';

interface Props extends Pick<FormProps, 'action' | 'method'> {
  /** The button that opens the dialog. */
  trigger: ReactNode;
  title: string;
  /** What will happen once the request is confirmed. */
  children: ReactNode;
  /** Fields the request needs filled in, sent along with it. */
  fields?: ReactNode;
  confirmLabel: string;
  /** How the confirming button looks. It warns by default, for requests that remove something. */
  confirmVariant?: ButtonVariant;
}

/** Asks the user to confirm before sending a request they shouldn't send by accident. */
export function ConfirmDialog({
  trigger,
  title,
  children,
  fields,
  confirmLabel,
  confirmVariant = 'danger',
  action,
  method,
}: Props) {
  return (
    <DialogTrigger>
      {trigger}
      <ModalOverlay className="fixed inset-0 z-10 flex items-center justify-center bg-black/40 p-4">
        <Modal className="w-full max-w-md rounded-lg border border-zinc-200 bg-white p-6 text-zinc-900 shadow-xl dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-100">
          <Dialog role="alertdialog" className="flex flex-col gap-4 outline-none">
            <Heading slot="title" className="text-lg font-semibold">
              {title}
            </Heading>
            <div className="text-sm text-zinc-600 dark:text-zinc-400">{children}</div>
            <Form action={action} method={method} className="flex flex-col gap-4">
              {({ processing }) => (
                <>
                  {fields}
                  <div className="flex justify-end gap-3">
                    <Button slot="close" variant="secondary" autoFocus>
                      <Trans comment="Button that closes a confirmation dialog without doing anything">Cancel</Trans>
                    </Button>
                    <Button type="submit" variant={confirmVariant} isPending={processing}>
                      {confirmLabel}
                    </Button>
                  </div>
                </>
              )}
            </Form>
          </Dialog>
        </Modal>
      </ModalOverlay>
    </DialogTrigger>
  );
}
