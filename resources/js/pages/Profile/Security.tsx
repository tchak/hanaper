import { ChangePassword } from '../../components/profile/ChangePassword';
import { type Passkey, Passkeys } from '../../components/profile/Passkeys';
import { type Session, Sessions } from '../../components/profile/Sessions';
import { TwoFactor } from '../../components/profile/TwoFactor';
import { ProfileLayout } from '../../layouts/ProfileLayout';

interface Props {
  /** Whether the user's primary address is confirmed, which a passkey and two-factor authentication take. */
  is_verified: boolean;
  /** Since when signing in takes a code, if it does. */
  two_factor_enabled_at: string | null;
  /** The user's passkeys, in the order they were added. */
  passkeys: Passkey[];
  /** The browsers the user is signed in from: the one being used first, then the most recently used. */
  sessions: Session[];
}

export default function Security({ is_verified, two_factor_enabled_at, passkeys, sessions }: Props) {
  return (
    <ProfileLayout current="security">
      <ChangePassword />

      <TwoFactor enabledAt={two_factor_enabled_at} canSetUp={is_verified} />

      <Passkeys passkeys={passkeys} canAdd={is_verified} />

      <Sessions sessions={sessions} />
    </ProfileLayout>
  );
}
