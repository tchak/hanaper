import { type ReactNode, useId } from 'react';
import { Group } from 'react-aria-components';

/** The properties of a node that are about the same thing, under a heading that says what. */
export function PropertyGroup({ title, children }: { title: ReactNode; children: ReactNode }) {
  const id = useId();

  return (
    <Group aria-labelledby={id} className="flex flex-col gap-4 border-t border-line pt-4">
      <h4 id={id} className="text-xs font-medium tracking-wide text-fg-subtle uppercase">
        {title}
      </h4>
      {children}
    </Group>
  );
}
