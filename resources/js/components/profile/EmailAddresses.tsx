import { Trans, useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { Badge } from '../Badge';
import { Button } from '../Button';
import { Card } from '../Card';
import { ConfirmDialog } from '../ConfirmDialog';
import { Form } from '../Form';
import { List, ListItem } from '../List';
import { Section } from '../Section';
import { muted } from '../styles';
import { TextField } from '../TextField';

export interface Email {
  id: string;
  email: string;
  /** The address the user signs in with and is written to. */
  primary: boolean;
  /** Whether the user has opened the link sent to the address. */
  confirmed: boolean;
}

/** The addresses of the user, each with what can be done with it, and the form that adds one. */
export function EmailAddresses({ emails }: { emails: Email[] }) {
  const { t } = useLingui();

  return (
    <Section title={<Trans comment="Heading above the list of a user's email addresses">Email addresses</Trans>}>
      <p className={`${muted} max-w-prose`}>
        <Trans>
          Your primary address is the one you sign in with, and the one we write to. An address has to be confirmed
          before it can become your primary one.
        </Trans>
      </p>

      <List>
        {emails.map(({ id, email, primary, confirmed }) => (
          <ListItem key={id}>
            <span className="flex flex-wrap items-center gap-2 text-sm">
              <span className="font-medium break-all">{email}</span>
              {primary && (
                <Badge>
                  <Trans comment="Badge next to the email address a user signs in with and is written to, in the list of their addresses">
                    Primary
                  </Trans>
                </Badge>
              )}
              {confirmed ? (
                <Badge tone="success">
                  <Trans comment="Badge next to an email address whose owner has opened the confirmation link sent to it">
                    Confirmed
                  </Trans>
                </Badge>
              ) : (
                <Badge tone="warning">
                  <Trans comment="Badge next to an email address whose owner hasn't opened the confirmation link sent to it yet">
                    Unconfirmed
                  </Trans>
                </Badge>
              )}
            </span>

            <span className="flex flex-wrap gap-2">
              {!confirmed && (
                <EmailAction
                  action={`/profile/emails/${id}/verification`}
                  method="post"
                  label={t({
                    comment:
                      'Accessible name of the button that sends the confirmation link again; {email} is the address it is sent to',
                    message: `Resend the confirmation link to ${email}`,
                  })}
                >
                  <Trans comment="Button next to an unconfirmed email address; sends the confirmation link to it again">
                    Resend confirmation
                  </Trans>
                </EmailAction>
              )}
              {confirmed && !primary && (
                <ConfirmDialog
                  trigger={
                    <Button
                      variant="secondary"
                      aria-label={t({
                        comment:
                          'Accessible name of the button that makes an email address the one the user signs in with; {email} is that address',
                        message: `Make ${email} your primary address`,
                      })}
                    >
                      <Trans comment="Button next to a confirmed email address; makes it the one the user signs in with and is written to">
                        Make primary
                      </Trans>
                    </Button>
                  }
                  title={t`Change your primary address?`}
                  confirmLabel={t({
                    comment: 'Button that confirms an email address should become the one the user signs in with',
                    message: 'Make primary',
                  })}
                  confirmVariant="primary"
                  action={`/profile/emails/${id}/promotion`}
                  method="post"
                  fields={
                    <TextField
                      label={t({
                        comment:
                          'Label of the field for the password the user has now, on the form that changes their primary email address',
                        message: 'Current password',
                      })}
                      name="current_password"
                      type="password"
                      autoComplete="current-password"
                      isRequired
                    />
                  }
                >
                  <Trans comment="{email} is the email address that is about to become the user's primary one">
                    You will sign in with {email}, and it is where we will send password reset links. Enter your
                    password to confirm it is you.
                  </Trans>
                </ConfirmDialog>
              )}
              {!primary && (
                <EmailAction
                  action={`/profile/emails/${id}`}
                  method="delete"
                  label={t({
                    comment:
                      "Accessible name of the button that removes an email address from the user's account; {email} is that address",
                    message: `Remove ${email}`,
                  })}
                >
                  <Trans comment="Button next to an email address that isn't the primary one; removes it from the user's account">
                    Remove
                  </Trans>
                </EmailAction>
              )}
            </span>
          </ListItem>
        ))}
      </List>

      <Card className="max-w-2xl">
        <Form
          action="/profile/emails"
          method="post"
          resetOnSuccess
          options={{ preserveScroll: true }}
          className="flex flex-col gap-4"
        >
          {({ processing }) => (
            <>
              <TextField
                label={t({
                  comment: 'Label of the field for an email address the user adds to their account',
                  message: 'New email address',
                })}
                description={t`We'll send a link to this address for you to confirm it.`}
                name="email"
                type="email"
                autoComplete="email"
                isRequired
              />
              <Button type="submit" isPending={processing} className="self-start">
                <Trans comment="Button that adds the email address typed in the field to the user's account">
                  Add address
                </Trans>
              </Button>
            </>
          )}
        </Form>
      </Card>
    </Section>
  );
}

/** One of the buttons next to an address. Each is a request of its own. */
function EmailAction({
  action,
  method,
  label,
  children,
}: {
  action: string;
  method: 'post' | 'delete';
  /** Says which address the button acts on, which its text doesn't. */
  label: string;
  children: ReactNode;
}) {
  return (
    <Form action={action} method={method} options={{ preserveScroll: true }}>
      {({ processing }) => (
        <Button type="submit" variant="secondary" isPending={processing} aria-label={label}>
          {children}
        </Button>
      )}
    </Form>
  );
}
