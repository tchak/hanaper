import type { ReactNode } from 'react';
import { Dialog, Heading, Modal, ModalOverlay } from 'react-aria-components';

interface Props {
  isOpen: boolean;
  onOpenChange: (isOpen: boolean) => void;
  title: ReactNode;
  children: ReactNode;
}

/**
 * A panel that slides over the right of the page, for editing something without leaving it. A click beside it
 * doesn't close it, which would lose what was typed: it closes on what its content says, or on Escape.
 */
export function Drawer({ isOpen, onOpenChange, title, children }: Props) {
  return (
    <ModalOverlay isOpen={isOpen} onOpenChange={onOpenChange} className="fixed inset-0 z-10 bg-black/40">
      <Modal className="fixed inset-y-0 right-0 w-full max-w-lg border-l border-line bg-surface text-fg shadow-xl">
        <Dialog className="flex h-full flex-col gap-4 overflow-y-auto p-6 outline-none">
          <Heading slot="title" className="text-lg font-heading">
            {title}
          </Heading>
          {children}
        </Dialog>
      </Modal>
    </ModalOverlay>
  );
}
