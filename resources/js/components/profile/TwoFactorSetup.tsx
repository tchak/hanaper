import { usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../Button';
import { Card } from '../Card';
import { ConfirmDialog } from '../ConfirmDialog';
import { Form } from '../Form';
import { Link } from '../Link';
import { Section } from '../Section';
import { muted } from '../styles';
import { TextField } from '../TextField';
import type { SharedProps } from '../../types';
import { useDates } from '../../useDates';

/** What an authenticator app takes to start giving the codes of the account. */
export interface PendingSetup {
  /** The secret as a QR code, in SVG, as the server drew it. */
  qr_code: string;
  /** The same secret, to type in an app that can't scan. */
  key: string;
}

export interface TwoFactorSetupProps {
  /** Since when signing in takes a code, if it does. */
  enabledAt: string | null;
  /** The setup the user started and hasn't confirmed yet. */
  setup: PendingSetup | null;
  /** The recovery codes, only right after they were made. */
  recoveryCodes: string[] | null;
  /** Whether the user administers the platform, or belongs to an organisation or a team, and so can't turn it off. */
  mustKeep: boolean;
  /** Where the user was going when they were sent or offered here. */
  next: string | null;
  /** Whether they were only offered to come, and so can go on without setting it up. */
  canSkip: boolean;
}

/** Whether the user administers the platform, which is then why they can't go without it. */
function useAdministers() {
  return usePage<SharedProps>().props.auth.user?.is_administrator ?? false;
}

const path = '/profile/two-factor';
const stay = { preserveScroll: true };

/** Turns two-factor authentication on in two steps, and then replaces what it goes by, or turns it off. */
export function TwoFactorSetup({ enabledAt, setup, recoveryCodes, mustKeep, next, canSkip }: TwoFactorSetupProps) {
  if (enabledAt) {
    return <Enabled enabledAt={enabledAt} recoveryCodes={recoveryCodes} mustKeep={mustKeep} next={next} />;
  }

  return setup ? <Pending setup={setup} /> : <Offer mustKeep={mustKeep} next={next} canSkip={canSkip} />;
}

function Offer({ mustKeep, next, canSkip }: Pick<TwoFactorSetupProps, 'mustKeep' | 'next' | 'canSkip'>) {
  const administers = useAdministers();
  return (
    <Card className="flex max-w-2xl flex-col gap-4">
      <p className="text-sm">
        <Trans>
          With two-factor authentication, signing in with your password also takes a code from an authenticator app on
          your phone. Someone who learns your password can't sign in without it.
        </Trans>
      </p>
      <p className={muted}>
        {administers ? (
          <Trans>You administer the platform, which takes two-factor authentication.</Trans>
        ) : mustKeep ? (
          <Trans>You belong to an organisation or a team, which takes two-factor authentication.</Trans>
        ) : (
          <Trans>
            You need it to create or join an organisation or a team. You can also set it up later, from your profile.
          </Trans>
        )}
      </p>
      <div className="flex flex-wrap items-center gap-3">
        <Form action={path} method="post" options={stay} confirmsIdentity>
          {({ processing }) => (
            <Button type="submit" isPending={processing}>
              <Trans comment="Button that starts setting two-factor authentication up">Set up</Trans>
            </Button>
          )}
        </Form>
        {/* Whoever was held on their way to a page would only be sent back here. */}
        {next && canSkip && (
          <Link href={next} variant="secondary">
            <Trans comment="Link that leaves the page offering to set two-factor authentication up, without doing it">
              Skip for now
            </Trans>
          </Link>
        )}
      </div>
    </Card>
  );
}

function Pending({ setup }: { setup: PendingSetup }) {
  const { t } = useLingui();

  return (
    <Card className="flex max-w-2xl flex-col gap-6">
      <div className="flex flex-col gap-3">
        <h2 className="font-heading">
          <Trans>1. Scan this code with your authenticator app</Trans>
        </h2>
        {/* Drawn by the server from the secret it has just made: nothing in it comes from a user. */}
        <div
          role="img"
          aria-label={t({
            comment: 'Accessible name of the QR code that an authenticator app scans to be set up',
            message: 'QR code for your authenticator app',
          })}
          className="size-48 self-start rounded-field bg-white p-2 [&>svg]:size-full"
          dangerouslySetInnerHTML={{ __html: setup.qr_code }}
        />
        <p className={muted}>
          <Trans>
            If you can't scan it, enter this key in the app instead:{' '}
            <code className="font-mono break-all text-fg">{setup.key}</code>
          </Trans>
        </p>
      </div>

      <div className="flex flex-col gap-3">
        <h2 className="font-heading">
          <Trans>2. Enter the code the app shows</Trans>
        </h2>
        <Form
          action={`${path}/confirmation`}
          method="post"
          options={stay}
          resetOnError
          confirmsIdentity
          className="flex flex-col gap-4"
        >
          {({ processing }) => (
            <>
              <TextField
                label={t({
                  comment: 'Label of the field for the 6-digit code shown by an authenticator app',
                  message: 'Authentication code',
                })}
                name="code"
                inputMode="numeric"
                autoComplete="one-time-code"
                isRequired
              />
              <Button type="submit" isPending={processing} className="self-start">
                <Trans comment="Button that turns two-factor authentication on, once the code of the authenticator app is typed">
                  Turn on
                </Trans>
              </Button>
            </>
          )}
        </Form>
      </div>

      <Form action={path} method="delete" options={stay} className="border-t border-line pt-4">
        {({ processing }) => (
          <Button type="submit" variant="secondary" isPending={processing}>
            <Trans comment="Button that gives up setting two-factor authentication up">Cancel setup</Trans>
          </Button>
        )}
      </Form>
    </Card>
  );
}

function Enabled({ enabledAt, recoveryCodes, mustKeep, next }: Omit<TwoFactorSetupProps, 'setup' | 'canSkip'>) {
  const administers = useAdministers();
  const { t } = useLingui();
  const days = useDates({ dateStyle: 'long' });
  const enabledOn = enabledAt && days.format(new Date(enabledAt));

  return (
    <>
      <Card className="flex max-w-2xl flex-col gap-4">
        <p className="text-sm">
          <Trans comment="{enabledOn} is a date, as in '11 December 2026'">
            Two-factor authentication has been on since {enabledOn}. Signing in with your password takes a code from
            your authenticator app.
          </Trans>
        </p>
        {next && (
          <Link href={next} variant="primary" className="self-start">
            <Trans comment="Link that leads on to where the user was going before setting two-factor authentication up">
              Continue
            </Trans>
          </Link>
        )}
      </Card>

      <Section title={<Trans comment="Heading above a user's recovery codes">Recovery codes</Trans>}>
        <p className={`${muted} max-w-prose`}>
          <Trans>
            A recovery code signs you in when you don't have your phone. Each works once. Keep them somewhere safe that
            isn't your phone, such as a password manager.
          </Trans>
        </p>
        {recoveryCodes && (
          <Card tone="info" className="flex max-w-2xl flex-col gap-3">
            <p className="text-sm font-medium">
              <Trans>Save these codes now: they won't be shown again.</Trans>
            </p>
            <ul
              aria-label={t({
                comment: "Accessible name of the list of a user's recovery codes",
                message: 'Recovery codes',
              })}
              className="grid grid-cols-2 gap-x-6 gap-y-1 font-mono text-sm"
            >
              {recoveryCodes.map((code) => (
                <li key={code}>{code}</li>
              ))}
            </ul>
          </Card>
        )}
        <ConfirmDialog
          trigger={
            <Button variant="secondary" className="self-start">
              <Trans comment="Button that replaces a user's recovery codes with new ones">Replace recovery codes</Trans>
            </Button>
          }
          title={t`Replace your recovery codes?`}
          confirmLabel={t({
            comment: "Button that confirms a user's recovery codes should be replaced",
            message: 'Replace codes',
          })}
          action={`${path}/recovery-codes`}
          method="post"
          options={stay}
          confirmsIdentity
        >
          <p>
            <Trans>The codes you have now will stop working. The new ones are shown once.</Trans>
          </p>
        </ConfirmDialog>
      </Section>

      <Section
        title={<Trans comment="Heading above what replaces a user's authenticator app">Authenticator app</Trans>}
      >
        <p className={`${muted} max-w-prose`}>
          <Trans>
            To use another phone or another app, replace your authenticator. The one you have now stops working at once,
            and your password alone signs in until the new one is set up.
          </Trans>
        </p>
        <ConfirmDialog
          trigger={
            <Button variant="secondary" className="self-start">
              <Trans comment="Button that starts setting another authenticator app up in place of the user's">
                Replace authenticator
              </Trans>
            </Button>
          }
          title={t`Replace your authenticator?`}
          confirmLabel={t({
            comment: "Button that confirms a user's authenticator app should be replaced",
            message: 'Replace authenticator',
          })}
          action={`${path}/replacement`}
          method="post"
          options={stay}
          confirmsIdentity
        >
          <p>
            <Trans>
              Your current authenticator and recovery codes will stop working, and you will be signed out of your other
              sessions. Have the new app at hand: you set it up right after.
            </Trans>
          </p>
        </ConfirmDialog>
      </Section>

      <Section
        title={
          <Trans context="heading" comment="Heading above what turns two-factor authentication off">
            Turn off
          </Trans>
        }
      >
        {administers ? (
          <p className={`${muted} max-w-prose`}>
            <Trans>
              You administer the platform, which takes two-factor authentication: it can't be turned off for as long as
              you do.
            </Trans>
          </p>
        ) : mustKeep ? (
          <p className={`${muted} max-w-prose`}>
            <Trans>
              You belong to an organisation or a team, which takes two-factor authentication: it can't be turned off
              until you have left them all.
            </Trans>
          </p>
        ) : (
          <>
            <p className={`${muted} max-w-prose`}>
              <Trans>
                Without two-factor authentication, your password alone signs in to your account, and you can't create or
                join an organisation or a team.
              </Trans>
            </p>
            <ConfirmDialog
              trigger={
                <Button variant="secondary" className="self-start">
                  <Trans comment="Button that turns two-factor authentication off for the user's account">
                    Turn off two-factor authentication
                  </Trans>
                </Button>
              }
              title={t`Turn two-factor authentication off?`}
              confirmLabel={t({
                comment: 'Button that confirms two-factor authentication should be turned off',
                message: 'Turn off',
              })}
              action={path}
              method="delete"
              options={stay}
              confirmsIdentity
            >
              <p>
                <Trans>
                  Your authenticator and recovery codes will stop working, and you will be signed out of your other
                  sessions.
                </Trans>
              </p>
            </ConfirmDialog>
          </>
        )}
      </Section>
    </>
  );
}
