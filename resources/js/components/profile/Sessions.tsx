import { Trans, useLingui } from '@lingui/react/macro';

import { Badge } from '../Badge';
import { Button } from '../Button';
import { Form } from '../Form';
import { List, ListItem } from '../List';
import { Section } from '../Section';
import { muted } from '../styles';
import { useDates } from '../../useDates';

export interface Session {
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

/** The browsers the user is signed in from, each of which can be signed out but the one being used. */
export function Sessions({ sessions }: { sessions: Session[] }) {
  const { t } = useLingui();
  const dates = useDates({ dateStyle: 'long', timeStyle: 'short' });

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
                  <Form action={`/profile/sessions/${session.key}`} method="delete" options={{ preserveScroll: true }}>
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
