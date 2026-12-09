import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from './Button';
import { Form } from './Form';
import { List, ListItem } from './List';
import { Section } from './Section';

export interface Invitation {
  id: string;
  email: string;
  expires_at: string;
  expired: boolean;
}

interface Props {
  invitations: Invitation[];
  /** The invitations URL of the organization or team; an invitation is cancelled at its own URL below it. */
  action: string;
}

/** The people invited to an organization or a team who haven't joined yet. Renders nothing without any. */
export function Invitations({ invitations, action }: Props) {
  const { t, i18n } = useLingui();
  const dates = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long' });

  if (invitations.length === 0) {
    return null;
  }

  return (
    <Section
      title={
        <Trans comment="Heading above the list of people invited to an organisation or a team who haven't joined yet">
          Invitations
        </Trans>
      }
    >
      <List>
        {invitations.map((invitation) => {
          const { email } = invitation;
          const date = dates.format(new Date(invitation.expires_at));

          return (
            <ListItem key={invitation.id}>
              <span className="flex flex-col gap-0.5 text-sm">
                {email}
                <span className="text-zinc-600 dark:text-zinc-400">
                  {invitation.expired ? (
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
            </ListItem>
          );
        })}
      </List>
    </Section>
  );
}
