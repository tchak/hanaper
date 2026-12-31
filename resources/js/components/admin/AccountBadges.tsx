import { Trans } from '@lingui/react/macro';

import { Badge } from '../Badge';

interface Props {
  isAdministrator: boolean;
  isLocked: boolean;
}

/** What sets an account apart from the others, for the administrators of the platform. Renders nothing for most. */
export function AccountBadges({ isAdministrator, isLocked }: Props) {
  return (
    <>
      {isAdministrator && (
        <Badge tone="info">
          <Trans comment="Badge next to an account, in the administration of the platform: its user is one of the administrators">
            Administrator
          </Trans>
        </Badge>
      )}
      {isLocked && (
        <Badge tone="danger">
          <Trans comment="Badge next to an account, in the administration of the platform: an administrator locked it, so its user can't sign in">
            Locked
          </Trans>
        </Badge>
      )}
    </>
  );
}
