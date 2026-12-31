import { Trans } from '@lingui/react/macro';

import { Link } from '../Link';
import { Section } from '../Section';
import { muted } from '../styles';
import { useDates } from '../../useDates';

interface Props {
  /** Since when signing in takes a code, if it does. */
  enabledAt: string | null;
  /** Whether the user can set it up, which takes a primary address that is confirmed. */
  canSetUp: boolean;
}

/** Whether signing in takes a code from the user's authenticator, and the way to where they set that up. */
export function TwoFactor({ enabledAt, canSetUp }: Props) {
  const days = useDates({ dateStyle: 'long' });
  const enabledOn = enabledAt && days.format(new Date(enabledAt));

  return (
    <Section
      title={
        <Trans comment="Heading of the part of the profile about two-factor authentication">
          Two-factor authentication
        </Trans>
      }
      action={
        (enabledAt || canSetUp) && (
          <Link href="/profile/two-factor" variant="secondary">
            {enabledAt ? (
              <Trans comment="Link from the profile to the page where users replace their authenticator app or their recovery codes">
                Manage
              </Trans>
            ) : (
              <Trans comment="Link from the profile to the page where users turn two-factor authentication on">
                Set up
              </Trans>
            )}
          </Link>
        )
      }
    >
      <p className={`${muted} max-w-prose`}>
        <Trans>
          With two-factor authentication, signing in with your password also takes a code from an authenticator app on
          your phone. Members of an organisation or of a team have to use it.
        </Trans>
      </p>
      <p className="text-sm">
        {enabledOn ? (
          <Trans comment="{enabledOn} is a date, as in '11 December 2026'">On since {enabledOn}.</Trans>
        ) : canSetUp ? (
          <Trans comment="Says that two-factor authentication isn't set up for the user's account">Off.</Trans>
        ) : (
          <Trans>Confirm your primary email address before setting up two-factor authentication.</Trans>
        )}
      </p>
    </Section>
  );
}
