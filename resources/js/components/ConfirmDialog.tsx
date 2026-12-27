import { Trans } from '@lingui/react/macro';
import type { ReactNode } from 'react';
import { Dialog, DialogTrigger, Heading, Modal, ModalOverlay } from 'react-aria-components';

import { Button, type ButtonVariant } from './Button';
import { Form, type FormProps } from './Form';

interface Props extends Pick<FormProps, 'action' | 'method' | 'options' | 'confirmsIdentity' | 'onHttpException'> {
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
  onOpenChange?: (isOpen: boolean) => void;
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
  options,
  confirmsIdentity,
  onHttpException,
  onOpenChange,
}: Props) {
  return (
    <DialogTrigger onOpenChange={onOpenChange}>
      {trigger}
      <ModalOverlay className="fixed inset-0 z-10 flex items-center justify-center bg-black/40 p-4">
        <Modal className="max-h-full w-full max-w-md overflow-y-auto rounded-box border border-line bg-surface p-6 text-fg shadow-xl">
          <Dialog role="alertdialog" className="flex flex-col gap-4 outline-none">
            {({ close }) => (
              <>
                <Heading slot="title" className="text-lg font-heading">
                  {title}
                </Heading>
                <div className="text-sm text-fg-muted">{children}</div>
                <Form
                  action={action}
                  method={method}
                  options={options}
                  confirmsIdentity={confirmsIdentity}
                  onHttpException={onHttpException}
                  // The page it is on may stay, with what opened it: a request that was accepted is done with.
                  onSuccess={close}
                  className="flex flex-col gap-4"
                >
                  {({ processing }) => (
                    <>
                      {fields}
                      <div className="flex justify-end gap-3">
                        <Button slot="close" variant="secondary" autoFocus>
                          <Trans comment="Button that closes a confirmation dialog without doing anything">
                            Cancel
                          </Trans>
                        </Button>
                        <Button type="submit" variant={confirmVariant} isPending={processing}>
                          {confirmLabel}
                        </Button>
                      </div>
                    </>
                  )}
                </Form>
              </>
            )}
          </Dialog>
        </Modal>
      </ModalOverlay>
    </DialogTrigger>
  );
}
