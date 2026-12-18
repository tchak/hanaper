import { Head, router, usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { forgetForms } from '../components/application/formState';
import { Link } from '../components/Link';
import { Menu, MenuItem, MenuSection, MenuSeparator } from '../components/Menu';
import { Notice } from '../components/Notice';
import type { SharedProps } from '../types';

interface Props {
  title: string;
  /** The trail to the page from one of the main lists: see `Breadcrumbs`. Those lists have none. */
  breadcrumbs?: ReactNode;
  children: ReactNode;
}

export function AppLayout({ title, breadcrumbs, children }: Props) {
  const { t } = useLingui();
  const { name, auth, navigation } = usePage<SharedProps>().props;

  return (
    <>
      <Head title={title} />

      <div className="min-h-screen bg-canvas text-fg">
        <header className="border-b border-line bg-surface">
          <div className="mx-auto flex max-w-6xl items-center gap-4 px-4 py-3 lg:px-8">
            {auth.user && (
              <Menu
                label={t({
                  comment:
                    'Accessible name of the button in the page header that opens the menu leading to organisations, teams and signing out',
                  message: 'Menu',
                })}
              >
                <MenuItem href="/organizations">
                  {t({
                    comment: 'Item of the header menu leading to the organisations the user belongs to',
                    message: 'Organisations',
                  })}
                </MenuItem>
                <MenuItem href="/teams">
                  {t({ comment: 'Item of the header menu leading to the teams the user belongs to', message: 'Teams' })}
                </MenuItem>
                <MenuSeparator />
                <MenuSection title={auth.user.email}>
                  <MenuItem href="/profile">
                    {t({
                      comment:
                        'Item of the header menu leading to the page where users manage their email addresses, their password, their passkeys and their sessions',
                      message: 'Profile',
                    })}
                  </MenuItem>
                  <MenuItem onAction={() => router.post('/signout', {}, { onSuccess: forgetForms })}>
                    {t({ comment: "Item of the header menu that ends the user's session", message: 'Sign out' })}
                  </MenuItem>
                </MenuSection>
              </Menu>
            )}

            <span className="truncate font-heading">{name}</span>

            {auth.user ? (
              (navigation.repositories || navigation.applications) && (
                <nav className="flex items-center gap-4 text-sm">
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
              )
            ) : (
              <nav className="ml-auto flex items-center gap-4 text-sm">
                <Link href="/signin">
                  <Trans
                    context="button"
                    comment="Link in the page header, shown to visitors who are not signed in, leading to the sign-in page"
                  >
                    Sign in
                  </Trans>
                </Link>
                <Link href="/signup" variant="primary">
                  <Trans comment="Link in the page header, shown to visitors who are not signed in, leading to the page where they create an account">
                    Sign up
                  </Trans>
                </Link>
              </nav>
            )}
          </div>
        </header>

        <main className="mx-auto flex max-w-6xl flex-col gap-6 px-4 py-6 lg:px-8 lg:py-8">
          {breadcrumbs}
          <Notice />
          {children}
        </main>
      </div>
    </>
  );
}
