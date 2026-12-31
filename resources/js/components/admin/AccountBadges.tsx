import { Trans } from '@lingui/react/macro';

import { Badge } from '../Badge';

interface Props {
  isAdministrator: boolean;
  isLocked: boolean;
  /** Whether their request to create organisations waits for an answer. */
  isRequesting?: boolean;
}

/** What sets an account apart from the others, for the administrators of the platform. Renders nothing for most. */
export function AccountBadges({ isAdministrator, isLocked, isRequesting }: Props) {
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
      {isRequesting && (
        <Badge tone="warning">
          <Trans comment="Badge next to an account, in the administration of the platform: its user asked to create organisations, and no administrator has answered yet">
            Asks to create organisations
          </Trans>
        </Badge>
      )}
    </>
  );
}
