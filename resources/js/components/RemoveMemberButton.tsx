import { Trans, useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { Button } from './Button';
import { ConfirmDialog } from './ConfirmDialog';

interface Props {
  email: string;
  /** The membership's URL. */
  action: string;
  /** What removing the member means, shown in the confirmation dialog. */
  children: ReactNode;
}

/** Removes someone from an organization or a team, once the user has confirmed. */
export function RemoveMemberButton({ email, action, children }: Props) {
  const { t } = useLingui();

  return (
    <ConfirmDialog
      trigger={
        <Button
          variant="secondary"
          aria-label={t({
            comment: "Accessible name of the Remove button in a list of members; {email} is the member's address",
            message: `Remove ${email}`,
          })}
        >
          <Trans comment="Button next to a member in a list of members; removes them from the organisation or team">
            Remove
          </Trans>
        </Button>
      }
      title={t`Remove this member?`}
      confirmLabel={t({
        comment: 'Button that confirms a member should be removed from an organisation or a team',
        message: 'Remove member',
      })}
      action={action}
      method="delete"
    >
      {children}
    </ConfirmDialog>
  );
}
