import { Link as InertiaLink, type InertiaLinkProps } from '@inertiajs/react';
import { Link as AriaLink, type LinkProps as AriaLinkProps } from 'react-aria-components';

import { type ButtonVariant, buttonClassName } from './Button';

const text =
  'rounded-sm font-medium text-zinc-900 underline underline-offset-4 outline-offset-2 outline-zinc-900 data-focus-visible:outline-2 data-hovered:text-black dark:text-zinc-100 dark:outline-zinc-100 dark:data-hovered:text-white';

/** A link in a row of tabs, each leading to its own page. Mark the page being shown with `aria-current="page"`. */
const tab =
  '-mb-px border-b-2 border-transparent px-1 pb-3 text-sm font-medium text-zinc-600 outline-offset-2 outline-zinc-900 data-current:border-zinc-900 data-current:text-zinc-900 data-focus-visible:outline-2 data-hovered:text-zinc-900 dark:text-zinc-400 dark:outline-zinc-100 dark:data-current:border-zinc-100 dark:data-current:text-zinc-100 dark:data-hovered:text-zinc-100';

/** A link that fills a card. Its content is the card's: see `CardLink`. */
const card =
  'flex flex-col gap-1 rounded-lg border border-zinc-200 bg-white p-6 outline-offset-2 outline-zinc-900 transition-colors data-focus-visible:outline-2 data-hovered:border-zinc-400 data-pressed:bg-zinc-50 dark:border-zinc-800 dark:bg-zinc-900 dark:outline-zinc-100 dark:data-hovered:border-zinc-600 dark:data-pressed:bg-zinc-800';

export interface LinkProps extends Omit<AriaLinkProps, 'className' | 'render'> {
  href: string;
  variant?: 'text' | 'tab' | 'card' | ButtonVariant;
  className?: string;
}

function linkClassName(variant: NonNullable<LinkProps['variant']>, className: string) {
  if (variant === 'text') return `${text} ${className}`;
  if (variant === 'tab') return `${tab} ${className}`;
  if (variant === 'card') return `${card} ${className}`;

  return buttonClassName(variant, className);
}

export function Link({ variant = 'text', className = '', ...props }: LinkProps) {
  return (
    <AriaLink
      {...props}
      className={linkClassName(variant, className)}
      // Inertia types its handlers for any element, where React Aria's are specific to the anchor...
      render={(domProps) =>
        'href' in domProps ? <InertiaLink {...(domProps as InertiaLinkProps)} /> : <span {...domProps} />
      }
    />
  );
}
