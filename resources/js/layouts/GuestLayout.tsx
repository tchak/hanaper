import { Head } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { Notice } from '../components/Notice';

interface Props {
  title: string;
  children: ReactNode;
  footer: ReactNode;
}

export function GuestLayout({ title, children, footer }: Props) {
  return (
    <>
      <Head title={title} />

      <div className="flex min-h-screen flex-col items-center justify-center bg-zinc-50 p-6 dark:bg-zinc-950">
        <main className="flex w-full max-w-sm flex-col gap-6">
          <h1 className="text-2xl font-semibold text-zinc-900 dark:text-zinc-100">{title}</h1>

          <Notice />

          <div className="flex flex-col gap-4 rounded-lg border border-zinc-200 bg-white p-6 dark:border-zinc-800 dark:bg-zinc-900">
            {children}
          </div>

          <p className="text-sm text-zinc-600 dark:text-zinc-400">{footer}</p>
        </main>
      </div>
    </>
  );
}
