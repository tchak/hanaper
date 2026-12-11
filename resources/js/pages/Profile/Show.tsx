import { usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { AddPasskeyForm } from '../../components/AddPasskeyForm';
import { Badge } from '../../components/Badge';
import { Button } from '../../components/Button';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { Form } from '../../components/Form';
import { List, ListItem } from '../../components/List';
import { Section } from '../../components/Section';
import { TextField } from '../../components/TextField';
import { AppLayout } from '../../layouts/AppLayout';
import type { SharedProps } from '../../types';

interface Email {
  id: string;
  email: string;
  /** The address the user signs in with and is written to. */
  primary: boolean;
  /** Whether the user has opened the link sent to the address. */
  confirmed: boolean;
}

interface Passkey {
  id: string;
  /** What the user called it when they added it. */
  name: string;
  created_at: string;
  last_used_at: string | null;
}

interface Session {
  /** Names the session in place of its ID, which stays on the server. */
  key: string;
  /** What the browser says it is. Either part may be missing when it doesn't say, or says it in a way we don't know. */
  device: {
    browser: string | null;
    system: string | null;
    /** A phone or a tablet, rather than a computer. */
    mobile: boolean;
  };
  ip_address: string | null;
  last_active_at: string;
  /** The session this page is being read from. */
  current: boolean;
}

interface Props {
  /** The user's addresses: the primary one first, then the others in the order they were added. */
  emails: Email[];
  /** The user's passkeys, in the order they were added. */
  passkeys: Passkey[];
  /** The browsers the user is signed in from: the one being used first, then the most recently used. */
  sessions: Session[];
}

const muted = 'text-sm text-fg-muted';
const card = 'rounded-box border border-line bg-surface p-6';

export default function Show({ emails, passkeys, sessions }: Props) {
  const { t, i18n } = useLingui();
  const { auth } = usePage<SharedProps>().props;
  const dates = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long', timeStyle: 'short' });
  const days = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long' });
  const title = t({
    comment:
      'Title of the page where users manage their email addresses, their password, their passkeys and their sessions',
    message: 'Profile',
  });

  function deviceName({ browser, system }: Session['device']) {
    if (browser && system) {
      return t({
        comment: '{browser} is the name of a web browser, {system} of an operating system, as in "Firefox on Windows"',
        message: `${browser} on ${system}`,
      });
    }

    return browser ?? system ?? t`Unknown browser`;
  }

  return (
    <AppLayout title={title}>
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">{title}</h1>
        <p className={muted}>{auth.user?.email}</p>
      </div>

      <EmailAddresses emails={emails} />

      <Section
        title={
          <Trans context="heading" comment="Heading above the form where users change their password">
            Change password
          </Trans>
        }
      >
        <Form
          action="/profile/password"
          method="put"
          resetOnSuccess
          resetOnError
          options={{ preserveScroll: true }}
          className={`${card} flex max-w-2xl flex-col gap-4`}
        >
          {({ processing }) => (
            <>
              <TextField
                label={t({
                  comment: 'Label of the field for the password the user has now, on the form that changes it',
                  message: 'Current password',
                })}
                name="current_password"
                type="password"
                autoComplete="current-password"
                isRequired
              />
              <TextField
                label={t({
                  comment: 'Label of the field for the password the user wants from now on',
                  message: 'New password',
                })}
                name="password"
                type="password"
                autoComplete="new-password"
                description={t`At least 8 characters. Changing your password signs you out of your other sessions, and we confirm the change by email.`}
                isRequired
              />
              <Button type="submit" isPending={processing} className="self-start">
                <Trans context="button" comment="Button that saves the user's new password">
                  Change password
                </Trans>
              </Button>
            </>
          )}
        </Form>
      </Section>

      <Section title={<Trans comment="Heading above the list of a user's passkeys">Passkeys</Trans>}>
        <p className={`${muted} max-w-prose`}>
          <Trans>
            A passkey signs you in without your password, using your device's screen lock or your password manager. It
            keeps working when you change your password.
          </Trans>
        </p>

        {passkeys.length > 0 && (
          <List>
            {passkeys.map((passkey) => {
              const { name } = passkey;
              const addedOn = days.format(new Date(passkey.created_at));
              const lastUsedOn = passkey.last_used_at && days.format(new Date(passkey.last_used_at));

              return (
                <ListItem key={passkey.id}>
                  <span className="flex flex-col gap-0.5 text-sm">
                    <span className="font-medium break-all">{name}</span>
                    <span className={muted}>
                      {lastUsedOn ? (
                        <Trans comment="{addedOn} and {lastUsedOn} are dates, as in '11 December 2026'">
                          Added on {addedOn} · Last used on {lastUsedOn}
                        </Trans>
                      ) : (
                        <Trans comment="{addedOn} is a date, as in '11 December 2026'">
                          Added on {addedOn} · Never used
                        </Trans>
                      )}
                    </span>
                  </span>

                  <Form action={`/profile/passkeys/${passkey.id}`} method="delete" options={{ preserveScroll: true }}>
                    {({ processing }) => (
                      <Button
                        type="submit"
                        variant="secondary"
                        isPending={processing}
                        aria-label={t({
                          comment:
                            "Accessible name of the button that removes a passkey from the user's account; {name} is what the user called the passkey",
                          message: `Remove the passkey ${name}`,
                        })}
                      >
                        <Trans comment="Button next to a passkey; removes it from the user's account, so it no longer signs in">
                          Remove
                        </Trans>
                      </Button>
                    )}
                  </Form>
                </ListItem>
              );
            })}
          </List>
        )}

        {emails.some((email) => email.primary && email.confirmed) ? (
          <AddPasskeyForm />
        ) : (
          <p className={muted}>
            <Trans>Confirm your primary email address before adding a passkey.</Trans>
          </p>
        )}
      </Section>

      <Section
        title={<Trans comment="Heading above the list of browsers the user is signed in from">Active sessions</Trans>}
        action={
          sessions.some((session) => !session.current) && (
            <Form action="/profile/other-sessions" method="delete" options={{ preserveScroll: true }}>
              {({ processing }) => (
                <Button type="submit" variant="secondary" isPending={processing}>
                  <Trans comment="Button above the list of active sessions; signs the user out of every browser but the one they are using">
                    Sign out other sessions
                  </Trans>
                </Button>
              )}
            </Form>
          )
        }
      >
        <p className={muted}>
          <Trans>The browsers you are signed in from. A session ends by itself once it is no longer used.</Trans>
        </p>

        {sessions.length > 0 && (
          <List>
            {sessions.map((session) => {
              const name = deviceName(session.device);
              const lastActiveAt = dates.format(new Date(session.last_active_at));

              return (
                <ListItem key={session.key}>
                  <span className="flex items-center gap-3">
                    <DeviceIcon mobile={session.device.mobile} />
                    <span className="flex flex-col gap-0.5 text-sm">
                      <span className="flex flex-wrap items-center gap-2 font-medium">
                        {name}
                        {session.current && (
                          <Badge>
                            <Trans comment="Badge next to the session the user is reading the page from, in the list of their active sessions">
                              This session
                            </Trans>
                          </Badge>
                        )}
                      </span>
                      <span className={muted}>
                        {session.ip_address && <>{session.ip_address} · </>}
                        <Trans comment="{lastActiveAt} is the date and time a session was last used">
                          Last active on {lastActiveAt}
                        </Trans>
                      </span>
                    </span>
                  </span>

                  {!session.current && (
                    <Form
                      action={`/profile/sessions/${session.key}`}
                      method="delete"
                      options={{ preserveScroll: true }}
                    >
                      {({ processing }) => (
                        <Button
                          type="submit"
                          variant="secondary"
                          isPending={processing}
                          aria-label={t({
                            comment:
                              'Accessible name of the Sign out button next to a session; {name} says which browser, as in "Firefox on Windows"',
                            message: `Sign out of ${name}`,
                          })}
                        >
                          <Trans comment="Button next to another of the user's active sessions; signs that browser out">
                            Sign out
                          </Trans>
                        </Button>
                      )}
                    </Form>
                  )}
                </ListItem>
              );
            })}
          </List>
        )}
      </Section>
    </AppLayout>
  );
}

/** A screen for a computer, a handset for a phone or a tablet. */
function DeviceIcon({ mobile }: { mobile: boolean }) {
  return (
    <span className="flex size-9 shrink-0 items-center justify-center rounded-control bg-subtle text-fg-muted">
      <svg aria-hidden viewBox="0 0 16 16" className="size-4 fill-none stroke-current stroke-[1.5]">
        {mobile ? (
          <path
            d="M5 1.75h6a1 1 0 0 1 1 1v10.5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V2.75a1 1 0 0 1 1-1ZM7 12h2"
            strokeLinecap="round"
          />
        ) : (
          <path
            d="M2.5 2.75h11a1 1 0 0 1 1 1v6.5a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1v-6.5a1 1 0 0 1 1-1ZM5.5 14.25h5M8 11.25v3"
            strokeLinecap="round"
          />
        )}
      </svg>
    </span>
  );
}

function EmailAddresses({ emails }: { emails: Email[] }) {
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

      <Form
        action="/profile/emails"
        method="post"
        resetOnSuccess
        options={{ preserveScroll: true }}
        className={`${card} flex max-w-2xl flex-col gap-4`}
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
