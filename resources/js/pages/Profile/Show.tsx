import { usePage } from '@inertiajs/react';

import { AccessTokens } from '../../components/profile/AccessTokens';
import { ChangePassword } from '../../components/profile/ChangePassword';
import { type Email, EmailAddresses } from '../../components/profile/EmailAddresses';
import { ChooseLanguage } from '../../components/profile/ChooseLanguage';
import { type Passkey, Passkeys } from '../../components/profile/Passkeys';
import { type Session, Sessions } from '../../components/profile/Sessions';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';
import type { SharedProps } from '../../types';

interface Props {
  title: string;
  /** The user's addresses: the primary one first, then the others in the order they were added. */
  emails: Email[];
  /** The user's passkeys, in the order they were added. */
  passkeys: Passkey[];
  /** The browsers the user is signed in from: the one being used first, then the most recently used. */
  sessions: Session[];
}

export default function Show({ title, emails, passkeys, sessions }: Props) {
  const { auth } = usePage<SharedProps>().props;

  return (
    <AppLayout>
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">{title}</h1>
        <p className={muted}>{auth.user?.email}</p>
      </div>

      <ChooseLanguage />

      <EmailAddresses emails={emails} />

      <ChangePassword />

      <Passkeys passkeys={passkeys} canAdd={emails.some((email) => email.primary && email.confirmed)} />

      <AccessTokens />

      <Sessions sessions={sessions} />
    </AppLayout>
  );
}
