import { Link as InertiaLink, type InertiaLinkProps } from '@inertiajs/react';
import { Link as AriaLink, type LinkProps as AriaLinkProps } from 'react-aria-components';

import { type ButtonVariant, buttonClassName } from './Button';

const text =
  'rounded-sm font-medium text-zinc-900 underline underline-offset-4 outline-offset-2 outline-zinc-900 data-focus-visible:outline-2 data-hovered:text-black dark:text-zinc-100 dark:outline-zinc-100 dark:data-hovered:text-white';

export interface LinkProps extends Omit<AriaLinkProps, 'className' | 'render'> {
  href: string;
  variant?: 'text' | ButtonVariant;
  className?: string;
}

export function Link({ variant = 'text', className = '', ...props }: LinkProps) {
  return (
    <AriaLink
      {...props}
      className={variant === 'text' ? `${text} ${className}` : buttonClassName(variant, className)}
      // Inertia types its handlers for any element, where React Aria's are specific to the anchor...
      render={(domProps) =>
        'href' in domProps ? <InertiaLink {...(domProps as InertiaLinkProps)} /> : <span {...domProps} />
      }
    />
  );
}
