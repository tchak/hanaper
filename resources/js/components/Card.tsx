import type { ReactNode } from 'react';

interface Props {
  /** How the card is laid out, and how wide it gets. */
  className?: string;
  children: ReactNode;
}

/** A box on the page, around a form or a few facts. For one that leads to a page, see `CardLink`. */
export function Card({ className = '', children }: Props) {
  return <div className={`rounded-box border border-line bg-surface p-6 ${className}`}>{children}</div>;
}
