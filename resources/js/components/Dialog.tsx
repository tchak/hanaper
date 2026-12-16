import type { ReactNode } from 'react';
import { Dialog as AriaDialog, DialogTrigger, Heading, Modal, ModalOverlay } from 'react-aria-components';

interface Props {
  /** The button that opens the dialog. */
  trigger: ReactNode;
  title: string;
  /** What the dialog holds, given what closes it. */
  children: (close: () => void) => ReactNode;
}

/** Something to fill in before going on with the page, over which it opens. A click beside it doesn't close it. */
export function Dialog({ trigger, title, children }: Props) {
  return (
    <DialogTrigger>
      {trigger}
      <ModalOverlay className="fixed inset-0 z-10 flex items-center justify-center bg-black/40 p-4">
        <Modal className="max-h-full w-full max-w-xl overflow-y-auto rounded-box border border-line bg-surface p-6 text-fg shadow-xl">
          <AriaDialog className="flex flex-col gap-4 outline-none">
            {({ close }) => (
              <>
                <Heading slot="title" className="text-lg font-heading">
                  {title}
                </Heading>
                {children(close)}
              </>
            )}
          </AriaDialog>
        </Modal>
      </ModalOverlay>
    </DialogTrigger>
  );
}
