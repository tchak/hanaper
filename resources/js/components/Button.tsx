import { useLingui } from '@lingui/react/macro';
import type { Ref } from 'react';
import {
  Button as AriaButton,
  type ButtonProps as AriaButtonProps,
  composeRenderProps,
  ProgressBar,
} from 'react-aria-components';

export type ButtonVariant = 'primary' | 'secondary' | 'danger';

const base =
  'inline-flex items-center justify-center rounded-control px-4 py-2 text-sm font-medium whitespace-nowrap outline-offset-2 outline-focus transition-colors data-disabled:opacity-50 data-focus-visible:outline-2 data-pending:opacity-70';

const variants: Record<ButtonVariant, string> = {
  primary: 'bg-primary text-primary-fg data-hovered:bg-primary-hover data-pressed:bg-primary-pressed',
  secondary: 'border border-secondary-line text-secondary-fg data-hovered:bg-subtle data-pressed:bg-subtle-strong',
  danger: 'bg-danger text-danger-fg data-hovered:bg-danger-hover data-pressed:bg-danger-pressed',
};

export function buttonClassName(variant: ButtonVariant = 'primary', className = '') {
  return `${base} ${variants[variant]} ${className}`;
}

export interface ButtonProps extends Omit<AriaButtonProps, 'className'> {
  variant?: ButtonVariant;
  className?: string;
  ref?: Ref<HTMLButtonElement>;
}

export function Button({ variant, className, children, ...props }: ButtonProps) {
  const { t } = useLingui();

  return (
    <AriaButton {...props} className={buttonClassName(variant, className)}>
      {composeRenderProps(children, (children) => (
        <>
          {children}
          {props.isPending && (
            <ProgressBar
              isIndeterminate
              aria-label={t({
                comment: 'Said by screen readers after the name of a button, while what it sent is on its way',
                message: 'pending',
              })}
              className="sr-only"
            />
          )}
        </>
      ))}
    </AriaButton>
  );
}
