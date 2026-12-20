import { Trans } from '@lingui/react/macro';

import { Link } from '../Link';
import { Section } from '../Section';
import { muted } from '../styles';

/** Where the profile leads to the user's access tokens. */
export function AccessTokens() {
  return (
    <Section
      title={<Trans comment="Heading of the part of the profile about access tokens">Access tokens</Trans>}
      action={
        <Link href="/profile/tokens" variant="secondary">
          <Trans comment="Link from the profile to the list of the user's access tokens">Manage tokens</Trans>
        </Link>
      }
    >
      <p className={`${muted} max-w-prose`}>
        <Trans>An access token lets a script or another application use your account through the API.</Trans>
      </p>
    </Section>
  );
}
