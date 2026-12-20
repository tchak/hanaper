import { usePage } from '@inertiajs/react';
import { useLingui } from '@lingui/react/macro';

import { AccessTokens } from '../../components/profile/AccessTokens';
import { ChangePassword } from '../../components/profile/ChangePassword';
import { type Email, EmailAddresses } from '../../components/profile/EmailAddresses';
import { type Passkey, Passkeys } from '../../components/profile/Passkeys';
import { type Session, Sessions } from '../../components/profile/Sessions';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';
import type { SharedProps } from '../../types';

interface Props {
  /** The user's addresses: the primary one first, then the others in the order they were added. */
  emails: Email[];
  /** The user's passkeys, in the order they were added. */
  passkeys: Passkey[];
  /** The browsers the user is signed in from: the one being used first, then the most recently used. */
  sessions: Session[];
}

export default function Show({ emails, passkeys, sessions }: Props) {
  const { t } = useLingui();
  const { auth } = usePage<SharedProps>().props;
  const title = t({
    comment:
      'Title of the page where users manage their email addresses, their password, their passkeys and their sessions',
    message: 'Profile',
  });

  return (
    <AppLayout title={title}>
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">{title}</h1>
        <p className={muted}>{auth.user?.email}</p>
      </div>

      <EmailAddresses emails={emails} />

      <ChangePassword />

      <Passkeys passkeys={passkeys} canAdd={emails.some((email) => email.primary && email.confirmed)} />

      <AccessTokens />

      <Sessions sessions={sessions} />
    </AppLayout>
  );
}
