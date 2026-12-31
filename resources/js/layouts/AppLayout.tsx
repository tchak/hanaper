import { router, usePage } from '@inertiajs/react';
import { plural } from '@lingui/core/macro';
import { Plural, Trans, useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { forgetForms } from '../components/application/formState';
import { Badge } from '../components/Badge';
import { Link } from '../components/Link';
import { Menu, MenuItem, MenuSection, MenuSeparator } from '../components/Menu';
import { Notice } from '../components/Notice';
import { TestNotice } from '../components/TestNotice';
import type { SharedProps } from '../types';

interface Props {
  /** The trail to the page from one of the main lists: see `Breadcrumbs`. Those lists have none. */
  breadcrumbs?: ReactNode;
  children: ReactNode;
}

export function AppLayout({ breadcrumbs, children }: Props) {
  const { t } = useLingui();
  const { title, name, is_test: isTest, auth, navigation } = usePage<SharedProps>().props;
  const invitations = navigation.invitations.organizations + navigation.invitations.teams;
  const organizations = t({
    comment: 'Item of the header menu leading to the organisations the user belongs to',
    message: 'Organisations',
  });
  const teams = t({ comment: 'Item of the header menu leading to the teams the user belongs to', message: 'Teams' });

  return (
    <div className="min-h-screen bg-canvas text-fg">
      <header className="border-b border-line bg-surface">
        <div className="mx-auto flex max-w-6xl items-center gap-4 px-4 py-3 lg:px-8">
          {auth.user && (
            <Menu
              label={
                invitations > 0
                  ? t({
                      comment:
                        'Accessible name of the button in the page header that opens the menu, while invitations to join an organisation or a team wait for the user',
                      message: plural(invitations, {
                        one: 'Menu, # invitation waiting for you',
                        other: 'Menu, # invitations waiting for you',
                      }),
                    })
                  : t({
                      comment:
                        'Accessible name of the button in the page header that opens the menu leading to organisations, teams and signing out',
                      message: 'Menu',
                    })
              }
              attention={invitations > 0}
            >
              <MenuItem href="/organizations" textValue={organizations}>
                <WithInvitations count={navigation.invitations.organizations}>{organizations}</WithInvitations>
              </MenuItem>
              <MenuItem href="/teams" textValue={teams}>
                <WithInvitations count={navigation.invitations.teams}>{teams}</WithInvitations>
              </MenuItem>
              {auth.user.is_administrator && (
                <MenuItem href="/admin/users">
                  {t({
                    comment:
                      'Item of the header menu, shown to the administrators of the platform only, leading to the list of all its accounts',
                    message: 'Administration',
                  })}
                </MenuItem>
              )}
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
                  <Link href="/applications" className="inline-flex items-center gap-2">
                    <Trans comment="Link in the page header to what the user has applied for, such as jobs or grants; not software">
                      Applications
                    </Trans>
                    <InvitationsBadge count={navigation.invitations.applications} />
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

      {/* Focused once the page is gone to: see `focusPages`. */}
      <main
        tabIndex={-1}
        aria-label={title}
        className="mx-auto flex max-w-6xl flex-col gap-6 px-4 py-6 outline-none lg:px-8 lg:py-8"
      >
        {breadcrumbs}
        {isTest && <TestNotice />}
        <Notice />
        {children}
      </main>
    </div>
  );
}

/** An item of the header menu, with how many invitations wait for the user on the page it leads to. */
function WithInvitations({ count, children }: { count: number; children: string }) {
  return (
    <>
      <span className="flex-1">{children}</span>
      <InvitationsBadge count={count} />
    </>
  );
}

/** How many invitations wait for the user on the page a link of the header leads to. Renders nothing without any. */
function InvitationsBadge({ count }: { count: number }) {
  if (count === 0) {
    return null;
  }

  return (
    <Badge tone="info">
      <span aria-hidden>{count}</span>
      <span className="sr-only">
        <Plural
          value={count}
          one="# invitation waiting"
          other="# invitations waiting"
          comment="Said after an item of the header menu, or the Applications link of the header, by assistive technology"
        />
      </span>
    </Badge>
  );
}
