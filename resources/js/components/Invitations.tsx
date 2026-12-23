import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from './Button';
import { Form } from './Form';
import { List, ListItem } from './List';
import { Section } from './Section';
import { useDates } from '../useDates';

export interface Invitation {
  id: string;
  email: string;
  expires_at: string;
  expired: boolean;
  /** When the person it was sent to declined it, which keeps them from being invited again until it expires. */
  declined_at: string | null;
}

interface Props {
  invitations: Invitation[];
  /** The invitations URL of the organization, team or application; an invitation is cancelled at its own URL below it. */
  action: string;
}

/** The people invited to an organization, a team or an application who haven't joined, or declined. Renders nothing without any. */
export function Invitations({ invitations, action }: Props) {
  const { t } = useLingui();
  const dates = useDates({ dateStyle: 'long' });

  if (invitations.length === 0) {
    return null;
  }

  return (
    <Section
      title={
        <Trans comment="Heading above the list of people invited to an organisation, a team or an application who haven't joined yet">
          Invitations
        </Trans>
      }
    >
      <List>
        {invitations.map((invitation) => {
          const { email } = invitation;
          const date = dates.format(new Date(invitation.expires_at));
          // It keeps the person from being invited again, which it is there to tell.
          const isRefused = invitation.declined_at !== null && !invitation.expired;
          const declinedOn = invitation.declined_at && dates.format(new Date(invitation.declined_at));

          return (
            <ListItem key={invitation.id}>
              <span className="flex flex-col gap-0.5 text-sm">
                {email}
                <span className="text-fg-muted">
                  {isRefused ? (
                    <Trans comment="Status of an invitation the person refused; {declinedOn} is when they did, and {date} the last day they can't be invited again">
                      Declined on {declinedOn}. They can be invited again after {date}.
                    </Trans>
                  ) : invitation.declined_at ? (
                    <Trans comment="Status of an invitation the person refused; {declinedOn} is when they did">
                      Declined on {declinedOn}
                    </Trans>
                  ) : invitation.expired ? (
                    <Trans comment="Status of an invitation that can no longer be used; {date} is when it stopped being valid">
                      Expired on {date}
                    </Trans>
                  ) : (
                    <Trans comment="Status of an invitation that can still be used; {date} is its last day">
                      Expires on {date}
                    </Trans>
                  )}
                </span>
              </span>

              {!isRefused && (
                <Form action={`${action}/${invitation.id}`} method="delete" options={{ preserveScroll: true }}>
                  {({ processing }) => (
                    <Button
                      type="submit"
                      variant="secondary"
                      isPending={processing}
                      aria-label={t({
                        comment:
                          'Accessible name of the Cancel button in the list of invitations; {email} is the invited address',
                        message: `Cancel the invitation of ${email}`,
                      })}
                    >
                      <Trans comment="Button next to an invitation; withdraws it so it can no longer be used">
                        Cancel invitation
                      </Trans>
                    </Button>
                  )}
                </Form>
              )}
            </ListItem>
          );
        })}
      </List>
    </Section>
  );
}
