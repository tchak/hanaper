import type { ReactNode } from 'react';
import { Tooltip as AriaTooltip, TooltipTrigger, type TooltipTriggerComponentProps } from 'react-aria-components';

interface Props extends Omit<TooltipTriggerComponentProps, 'children'> {
  /** What the tooltip says. */
  content: ReactNode;
  /** The focusable React Aria component the tooltip tells more of. */
  children: ReactNode;
}

/** A short text shown on hover or focus of its trigger. Never on touch: it can only repeat what is on the page. */
export function Tooltip({ content, children, ...props }: Props) {
  return (
    <TooltipTrigger {...props}>
      {children}
      <AriaTooltip
        offset={6}
        className="max-w-sm rounded-control bg-fg px-2 py-1 text-xs break-words text-surface shadow-lg"
      >
        {content}
      </AriaTooltip>
    </TooltipTrigger>
  );
}
