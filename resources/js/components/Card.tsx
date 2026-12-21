import type { ReactNode } from 'react';

const tones = {
  neutral: 'border-line',
  info: 'border-info-line',
};

interface Props {
  /** What the border says: `info` sets the card apart from those around it. */
  tone?: keyof typeof tones;
  /** How the card is laid out, and how wide it gets. */
  className?: string;
  children: ReactNode;
}

/** A box on the page, around a form or a few facts. For one that leads to a page, see `CardLink`. */
export function Card({ tone = 'neutral', className = '', children }: Props) {
  return <div className={`rounded-box border bg-surface p-6 ${tones[tone]} ${className}`}>{children}</div>;
}
