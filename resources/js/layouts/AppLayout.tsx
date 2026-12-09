import { Head, usePage } from '@inertiajs/react';
import { Trans } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { Button } from '../components/Button';
import { Form } from '../components/Form';
import { Notice } from '../components/Notice';
import type { SharedProps } from '../types';

interface Props {
  title: string;
  children: ReactNode;
}

export function AppLayout({ title, children }: Props) {
  const { name, auth } = usePage<SharedProps>().props;

  return (
    <>
      <Head title={title} />

      <div className="min-h-screen bg-zinc-50 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
        <header className="border-b border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
          <div className="mx-auto flex max-w-3xl items-center justify-between gap-4 px-6 py-3">
            <span className="font-semibold">{name}</span>

            <div className="flex items-center gap-4">
              <span className="text-sm text-zinc-600 dark:text-zinc-400">{auth.user?.email}</span>
              <Form action="/signout" method="post">
                {({ processing }) => (
                  <Button type="submit" variant="secondary" isPending={processing}>
                    <Trans comment="Button in the page header that ends the user's session">Sign out</Trans>
                  </Button>
                )}
              </Form>
            </div>
          </div>
        </header>

        <main className="mx-auto flex max-w-3xl flex-col gap-6 px-6 py-8">
          <Notice />
          {children}
        </main>
      </div>
    </>
  );
}
