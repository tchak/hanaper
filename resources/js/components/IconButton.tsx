import type { Ref } from 'react';
import { Button as AriaButton, type ButtonProps as AriaButtonProps } from 'react-aria-components';

export interface IconButtonProps extends Omit<AriaButtonProps, 'className' | 'aria-label'> {
  /** Names the button for assistive technology: it only shows an icon. */
  label: string;
  ref?: Ref<HTMLButtonElement>;
}

/** A button that shows an icon and nothing else. */
export function IconButton({ label, ...props }: IconButtonProps) {
  return (
    <AriaButton
      {...props}
      aria-label={label}
      className="inline-flex size-8 shrink-0 items-center justify-center rounded-control text-fg-muted outline-offset-2 outline-focus transition-colors data-disabled:opacity-40 data-focus-visible:outline-2 data-hovered:bg-subtle data-hovered:text-fg data-pressed:bg-subtle-strong"
    />
  );
}
