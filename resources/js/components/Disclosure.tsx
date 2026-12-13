import { ChevronRight } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button, Disclosure as AriaDisclosure, DisclosurePanel, Heading } from 'react-aria-components';

interface Props {
  /** What stays in view, and is pressed to show or hide the rest. */
  title: ReactNode;
  /** The level of the heading the title is, under the headings around it. */
  level?: number;
  children: ReactNode;
}

/** Content kept folded under its title until it is asked for. */
export function Disclosure({ title, level = 3, children }: Props) {
  return (
    <AriaDisclosure className="group flex flex-col">
      <Heading level={level}>
        <Button
          slot="trigger"
          className="flex items-start gap-2 rounded-control text-start text-sm outline-offset-2 outline-focus data-focus-visible:outline-2 data-hovered:underline"
        >
          <ChevronRight
            aria-hidden
            className="mt-0.5 size-4 shrink-0 text-fg-muted transition-transform group-data-expanded:rotate-90"
          />
          <span>{title}</span>
        </Button>
      </Heading>
      <DisclosurePanel className="h-(--disclosure-panel-height) overflow-clip motion-safe:transition-[height]">
        <div className="pt-3">{children}</div>
      </DisclosurePanel>
    </AriaDisclosure>
  );
}
