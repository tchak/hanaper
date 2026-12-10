import { Head, usePage } from '@inertiajs/react';
import { Trans } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { Button } from '../components/Button';
import { Form } from '../components/Form';
import { Link } from '../components/Link';
import { Notice } from '../components/Notice';
import type { SharedProps } from '../types';

interface Props {
  title: string;
  children: ReactNode;
}

export function AppLayout({ title, children }: Props) {
  const { name, auth, navigation } = usePage<SharedProps>().props;

  return (
    <>
      <Head title={title} />

      <div className="min-h-screen bg-zinc-50 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
        <header className="border-b border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
          <div className="mx-auto flex max-w-6xl items-center justify-between gap-4 px-4 py-3 lg:px-8">
            <div className="flex items-center gap-6">
              <span className="font-semibold">{name}</span>
              <nav className="flex items-center gap-4 text-sm">
                <Link href="/organizations">
                  <Trans comment="Link in the page header to the organisations the user belongs to">
                    Organisations
                  </Trans>
                </Link>
                {navigation.repositories && (
                  <Link href="/repositories">
                    <Trans comment="Link in the page header to the repositories assigned to the user's teams">
                      Repositories
                    </Trans>
                  </Link>
                )}
                {navigation.applications && (
                  <Link href="/applications">
                    <Trans comment="Link in the page header to what the user has applied for, such as jobs or grants; not software">
                      Applications
                    </Trans>
                  </Link>
                )}
              </nav>
            </div>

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

        <main className="mx-auto flex max-w-6xl flex-col gap-6 px-4 py-6 lg:px-8 lg:py-8">
          <Notice />
          {children}
        </main>
      </div>
    </>
  );
}
