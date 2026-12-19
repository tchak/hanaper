import { Link as InertiaLink, type InertiaLinkProps } from '@inertiajs/react';
import type { AnchorHTMLAttributes } from 'react';
import { Link as AriaLink, type LinkProps as AriaLinkProps } from 'react-aria-components';

import { type ButtonVariant, buttonClassName } from './Button';

const text =
  'rounded-sm font-medium text-link underline underline-offset-4 outline-offset-2 outline-focus data-focus-visible:outline-2 data-hovered:text-link-hover';

/** A link in a row of tabs, each leading to its own page. Mark the page being shown with `aria-current="page"`. */
const tab =
  '-mb-px border-b-2 border-transparent px-1 pb-3 text-sm font-medium text-fg-muted outline-offset-2 outline-focus data-current:border-primary data-current:text-primary data-focus-visible:outline-2 data-hovered:text-fg';

/** A link that fills a card. Its content is the card's: see `CardLink`. */
const card =
  'flex flex-col gap-1 rounded-box border border-line bg-surface p-6 outline-offset-2 outline-focus transition-colors data-focus-visible:outline-2 data-hovered:border-line-hover data-pressed:bg-subtle';

export interface LinkProps extends Omit<AriaLinkProps, 'className' | 'render'> {
  /** Left out only where React Aria makes a link of the page being shown, as the last of its breadcrumbs. */
  href?: string;
  /** `plain` leaves the link to its `className` alone. */
  variant?: 'text' | 'tab' | 'card' | 'plain' | ButtonVariant;
  className?: string;
}

function linkClassName(variant: NonNullable<LinkProps['variant']>, className: string) {
  if (variant === 'text') return `${text} ${className}`;
  if (variant === 'tab') return `${tab} ${className}`;
  if (variant === 'card') return `${card} ${className}`;
  if (variant === 'plain') return className;

  return buttonClassName(variant, className);
}

export function Link({ variant = 'text', className = '', ...props }: LinkProps) {
  return (
    <AriaLink
      {...props}
      className={linkClassName(variant, className)}
      render={({ href, ...domProps }: AnchorHTMLAttributes<HTMLElement>) =>
        // React Aria expects a span of a disabled link, and hands it the `href` all the same...
        href === undefined || props.isDisabled ? (
          <span {...domProps} />
        ) : props.download ? (
          // A file is no page: Inertia would visit it and find no page in the response...
          <a {...(domProps as AnchorHTMLAttributes<HTMLAnchorElement>)} href={href} />
        ) : (
          // Inertia types its handlers for any element, where React Aria's are specific to the anchor...
          <InertiaLink {...(domProps as Omit<InertiaLinkProps, 'href'>)} href={href} />
        )
      }
    />
  );
}
