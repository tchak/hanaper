import { usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { Card } from '../components/Card';
import { Notice } from '../components/Notice';
import type { SharedProps } from '../types';

interface Props {
  children: ReactNode;
  footer: ReactNode;
}

export function GuestLayout({ children, footer }: Props) {
  const { title } = usePage<SharedProps>().props;

  return (
    <div className="flex min-h-screen flex-col items-center justify-center bg-canvas p-6">
      {/* Focused once the page is gone to: see `focusPages`. */}
      <main tabIndex={-1} aria-label={title} className="flex w-full max-w-sm flex-col gap-6 outline-none">
        <h1 className="text-2xl font-heading text-fg">{title}</h1>

        <Notice />

        <Card className="flex flex-col gap-4">{children}</Card>

        <p className="text-sm text-fg-muted">{footer}</p>
      </main>
    </div>
  );
}
