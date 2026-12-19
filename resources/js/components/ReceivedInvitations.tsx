import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from './Button';
import { ConfirmDialog } from './ConfirmDialog';
import { Form } from './Form';
import { Link } from './Link';
import { List, ListItem } from './List';
import { Section } from './Section';
import { muted } from './styles';

export interface ReceivedInvitation {
  id: string;
  /** The address it was sent to, one of the user's. */
  email: string;
  /** Whether the user confirmed that address, which they have to before they answer. */
  confirmed: boolean;
  expires_at: string;
  /** The address of whoever sent it, if they still have an account. */
  invited_by: string | null;
  /** What the user is invited to join. */
  name: string;
  /** The organisation of a team, said next to its name. */
  organization?: string;
  /** The invitation's own URL, which its answers are sent below. */
  url: string;
}

/** The invitations waiting for the user to accept or decline them. Renders nothing without any. */
export function ReceivedInvitations({ invitations }: { invitations: ReceivedInvitation[] }) {
  const { t, i18n } = useLingui();
  const dates = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long' });

  if (invitations.length === 0) {
    return null;
  }

  return (
    <Section
      title={
        <Trans comment="Heading above the invitations to join an organisation or a team that the user hasn't answered yet">
          Invitations waiting for you
        </Trans>
      }
    >
      <List>
        {invitations.map((invitation) => {
          const { name, email, url } = invitation;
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
                {!invitation.confirmed && (
                  <span className={muted}>
                    <Trans comment="{email} is the user's own address, which the invitation was sent to">
                      Sent to {email}. <Link href="/profile">Confirm this address</Link> to answer it.
                    </Trans>
                  </span>
                )}
              </span>

              {invitation.confirmed && (
                <span className="flex gap-2">
                  <Form action={`${url}/acceptance`} method="post">
                    {({ processing }) => (
                      <Button
                        type="submit"
                        isPending={processing}
                        aria-label={t({
                          comment:
                            'Accessible name of the Accept button next to an invitation; {name} is the organisation or team',
                          message: `Accept the invitation to join ${name}`,
                        })}
                      >
                        <Trans comment="Button next to an invitation; makes the user a member of the organisation or team">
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
                            'Accessible name of the Decline button next to an invitation; {name} is the organisation or team',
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
                    <Trans comment="{name} is the organisation or team the user was invited to join">
                      You won't join {name}, and won't be invited to it again until this invitation would have expired.
                    </Trans>
                  </ConfirmDialog>
                </span>
              )}
            </ListItem>
          );
        })}
      </List>
    </Section>
  );
}
