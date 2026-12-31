import { usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { Breadcrumb, Breadcrumbs, ProfileBreadcrumb } from '../components/Breadcrumbs';
import { Link } from '../components/Link';
import { muted } from '../components/styles';
import type { SharedProps } from '../types';
import { AppLayout } from './AppLayout';

type Tab = 'account' | 'security' | 'tokens';

interface Props {
  /** The page being shown. */
  current: Tab;
  children: ReactNode;
}

/** The pages of the user's own account: who they are signed in as, and tabs to move between them. */
export function ProfileLayout({ current, children }: Props) {
  const { t } = useLingui();
  const { auth, title } = usePage<SharedProps>().props;
  const currentPage = (tab: Tab) => (tab === current ? 'page' : undefined);

  const security = (
    <Trans comment="Tab of the profile, and breadcrumb, that lead to the user's password, two-factor authentication, passkeys and sessions">
      Security
    </Trans>
  );
  const tokens = (
    <Trans comment="Tab of the profile, and breadcrumb, that lead to the user's access tokens">Access tokens</Trans>
  );

  return (
    <AppLayout
      // The account page is where the trail of the others starts.
      breadcrumbs={
        current !== 'account' && (
          <Breadcrumbs>
            <ProfileBreadcrumb />
            <Breadcrumb>{current === 'security' ? security : tokens}</Breadcrumb>
          </Breadcrumbs>
        )
      }
    >
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">
          {/* The title of the account page is the name of them all. */}
          {current === 'account' ? (
            title
          ) : (
            <Trans comment="Heading of the pages where users manage their own account">Profile</Trans>
          )}
        </h1>
        <p className={muted}>{auth.user?.email}</p>
      </div>

      <nav
        aria-label={t({
          comment: "Accessible name of the tabs that lead to the pages of the user's own account",
          message: 'Profile',
        })}
        className="flex gap-6 border-b border-line"
      >
        <Link href="/profile" variant="tab" aria-current={currentPage('account')}>
          <Trans comment="Tab of the profile that leads to the user's language and email addresses">Account</Trans>
        </Link>
        <Link href="/profile/security" variant="tab" aria-current={currentPage('security')}>
          {security}
        </Link>
        <Link href="/profile/tokens" variant="tab" aria-current={currentPage('tokens')}>
          {tokens}
        </Link>
      </nav>

      {children}
    </AppLayout>
  );
}
