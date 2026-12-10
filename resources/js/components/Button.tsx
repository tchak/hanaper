import { Button as AriaButton, type ButtonProps as AriaButtonProps } from 'react-aria-components';

export type ButtonVariant = 'primary' | 'secondary' | 'danger';

const base =
  'inline-flex items-center justify-center rounded-md px-4 py-2 text-sm font-medium whitespace-nowrap outline-offset-2 outline-zinc-900 transition-colors data-disabled:opacity-50 data-focus-visible:outline-2 data-pending:opacity-70 dark:outline-zinc-100';

const variants: Record<ButtonVariant, string> = {
  primary:
    'bg-zinc-900 text-white data-hovered:bg-zinc-700 data-pressed:bg-zinc-800 dark:bg-zinc-100 dark:text-zinc-900 dark:data-hovered:bg-white dark:data-pressed:bg-zinc-200',
  secondary:
    'border border-zinc-300 text-zinc-900 data-hovered:bg-zinc-100 data-pressed:bg-zinc-200 dark:border-zinc-700 dark:text-zinc-100 dark:data-hovered:bg-zinc-800 dark:data-pressed:bg-zinc-700',
  danger:
    'bg-red-600 text-white data-hovered:bg-red-500 data-pressed:bg-red-700 dark:bg-red-500 dark:data-hovered:bg-red-400 dark:data-pressed:bg-red-600',
};

export function buttonClassName(variant: ButtonVariant = 'primary', className = '') {
  return `${base} ${variants[variant]} ${className}`;
}

export interface ButtonProps extends Omit<AriaButtonProps, 'className'> {
  variant?: ButtonVariant;
  className?: string;
}

export function Button({ variant, className, ...props }: ButtonProps) {
  return <AriaButton {...props} className={buttonClassName(variant, className)} />;
}
