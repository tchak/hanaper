import type { ReactNode } from 'react';

import { Link } from './Link';

interface Props {
  href: string;
  title: ReactNode;
  /** What the page the card leads to is for. */
  children: ReactNode;
}

/** A card that leads to a page, for a grid of the places a page gives access to. */
export function CardLink({ href, title, children }: Props) {
  return (
    <Link href={href} variant="card">
      <span className="font-semibold">{title}</span>
      <span className="text-sm font-normal text-zinc-600 dark:text-zinc-400">{children}</span>
    </Link>
  );
}
