import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from './Button';
import { ConfirmDialog } from './ConfirmDialog';
import { Form } from './Form';
import { List, ListItem } from './List';
import { Section } from './Section';
import { muted } from './styles';
import { useDates } from '../useDates';

export interface ReceivedInvitation {
  id: string;
  expires_at: string;
  /** The address of whoever sent it, if they still have an account. */
  invited_by: string | null;
  /** What the user is invited to join: an organisation, a team, or the repository of an application. */
  name: string;
  /** The organisation of a team or a repository, said next to its name. */
  organization?: string;
  /** The invitation's own URL, which its answers are sent below. */
  url: string;
}

/** The invitations waiting for the user to accept or decline them. Renders nothing without any. */
export function ReceivedInvitations({ invitations }: { invitations: ReceivedInvitation[] }) {
  const { t } = useLingui();
  const dates = useDates({ dateStyle: 'long' });

  if (invitations.length === 0) {
    return null;
  }

  return (
    <Section
      title={
        <Trans comment="Heading above the invitations to join an organisation, a team or an application that the user hasn't answered yet">
          Invitations waiting for you
        </Trans>
      }
    >
      <List>
        {invitations.map((invitation) => {
          const { name, url } = invitation;
          const inviter = invitation.invited_by;
          const date = dates.format(new Date(invitation.expires_at));

          return (
            <ListItem key={invitation.id}>
              <span className="flex flex-col gap-0.5">
                <span className="flex flex-wrap items-baseline gap-x-2">
                  <span className="font-medium">{name}</span>
                  {invitation.organization && <span className={muted}>{invitation.organization}</span>}
                </span>
                <span className={muted}>
                  {inviter ? (
                    <Trans comment="Who sent an invitation the user hasn't answered; {inviter} is their email address, {date} the invitation's last day">
                      Invited by {inviter}. Expires on {date}.
                    </Trans>
                  ) : (
                    <Trans comment="An invitation whose sender no longer has an account; {date} is its last day">
                      Expires on {date}.
                    </Trans>
                  )}
                </span>
              </span>

              <span className="flex gap-2">
                <Form action={`${url}/acceptance`} method="post">
                  {({ processing }) => (
                    <Button
                      type="submit"
                      isPending={processing}
                      aria-label={t({
                        comment:
                          'Accessible name of the Accept button next to an invitation; {name} is the organisation, the team, or the repository of the application',
                        message: `Accept the invitation to join ${name}`,
                      })}
                    >
                      <Trans comment="Button next to an invitation; makes the user a member of the organisation or team, or an owner of the application">
                        Accept
                      </Trans>
                    </Button>
                  )}
                </Form>
                <ConfirmDialog
                  trigger={
                    <Button
                      variant="secondary"
                      aria-label={t({
                        comment:
                          'Accessible name of the Decline button next to an invitation; {name} is the organisation, the team, or the repository of the application',
                        message: `Decline the invitation to join ${name}`,
                      })}
                    >
                      <Trans comment="Button next to an invitation; refuses it">Decline</Trans>
                    </Button>
                  }
                  title={t`Decline this invitation?`}
                  confirmLabel={t({
                    comment: 'Button that confirms the user refuses an invitation',
                    message: 'Decline invitation',
                  })}
                  action={`${url}/rejection`}
                  method="post"
                >
                  <Trans comment="{name} is the organisation, the team, or the repository of the application the user was invited to join">
                    You won't join {name}, and won't be invited to it again until this invitation would have expired.
                  </Trans>
                </ConfirmDialog>
              </span>
            </ListItem>
          );
        })}
      </List>
    </Section>
  );
}
