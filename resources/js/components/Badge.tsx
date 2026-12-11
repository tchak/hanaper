import type { ReactNode } from 'react';

export type BadgeTone = 'neutral' | 'info' | 'success' | 'warning' | 'danger';

const tones: Record<BadgeTone, string> = {
  neutral: 'bg-subtle text-fg-muted',
  info: 'bg-info-soft text-info-soft-fg',
  success: 'bg-success-soft text-success-soft-fg',
  warning: 'bg-warning-soft text-warning-soft-fg',
  danger: 'bg-danger-soft text-danger-soft-fg',
};

export function Badge({ tone = 'neutral', children }: { tone?: BadgeTone; children: ReactNode }) {
  return (
    <span
      className={`rounded-badge px-2 py-0.5 text-xs font-badge whitespace-nowrap [text-transform:var(--badge-case)] ${tones[tone]}`}
    >
      {children}
    </span>
  );
}
