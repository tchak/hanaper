import { Trans, useLingui } from '@lingui/react/macro';

import { AccountBadges } from '../../../components/admin/AccountBadges';
import { Badge } from '../../../components/Badge';
import { AccountsBreadcrumb, Breadcrumb, Breadcrumbs } from '../../../components/Breadcrumbs';
import { Button } from '../../../components/Button';
import { Card } from '../../../components/Card';
import { ConfirmDialog } from '../../../components/ConfirmDialog';
import { EmptyList, List } from '../../../components/List';
import { Section } from '../../../components/Section';
import { muted } from '../../../components/styles';
import { TextField } from '../../../components/TextField';
import { AppLayout } from '../../../layouts/AppLayout';
import { useDates } from '../../../useDates';

interface Account {
  id: string;
  /** Their primary address. */
  email: string;
  created_at: string;
  has_two_factor: boolean;
  administrator_since: string | null;
  locked_at: string | null;
}

interface Email {
  email: string;
  is_confirmed: boolean;
  is_primary: boolean;
}

/** What an administrator did to the account. Only the first administrators are made by nobody, from the command line. */
type AccountEvent = { id: string; reason: string | null; created_at: string } & (
  | { kind: 'administrator_added'; administrator: string | null }
  | { kind: 'administrator_removed' | 'locked' | 'unlocked'; administrator: string }
);

interface Props {
  title: string;
  user: Account;
  emails: Email[];
  /** The names of the organisations they belong to. */
  organizations: string[];
  /** The history of the account, the latest first. */
  events: AccountEvent[];
  /** What the administrator may do to it: not all of it to their own. */
  can: { lock: boolean; promote: boolean; demote: boolean };
}

export default function Show({ title, user, emails, organizations, events, can }: Props) {
  const { i18n } = useLingui();
  const days = useDates({ dateStyle: 'long' });
  const moments = useDates({ dateStyle: 'long', timeStyle: 'short' });
  const createdOn = days.format(new Date(user.created_at));
  const isAdministrator = user.administrator_since !== null;
  const isLocked = user.locked_at !== null;

  return (
    <AppLayout
      breadcrumbs={
        <Breadcrumbs>
          <AccountsBreadcrumb />
          <Breadcrumb isName>{user.email}</Breadcrumb>
        </Breadcrumbs>
      }
    >
      <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
        <h1 className="text-2xl font-heading break-all">{title}</h1>
        <AccountBadges isAdministrator={isAdministrator} isLocked={isLocked} />
      </div>

      <Card className="flex flex-col gap-4">
        <dl className="grid gap-x-8 gap-y-4 text-sm sm:grid-cols-[auto_1fr]">
          <dt className="font-medium">
            <Trans comment="Label, on the page of an account in the administration, of the day it was created">
              Created
            </Trans>
          </dt>
          <dd>{createdOn}</dd>

          <dt className="font-medium">
            <Trans comment="Label, on the page of an account in the administration, of the list of its email addresses">
              Email addresses
            </Trans>
          </dt>
          <dd>
            <ul className="flex flex-col gap-1">
              {emails.map((email) => (
                <li key={email.email} className="flex flex-wrap items-baseline gap-2">
                  <span className="break-all">{email.email}</span>
                  {email.is_primary && (
                    <Badge>
                      <Trans comment="Badge next to the email address an account signs in with and is written to">
                        Primary
                      </Trans>
                    </Badge>
                  )}
                  {!email.is_confirmed && (
                    <Badge tone="warning">
                      <Trans comment="Badge next to an email address of an account that its user has yet to confirm">
                        Unconfirmed
                      </Trans>
                    </Badge>
                  )}
                </li>
              ))}
            </ul>
          </dd>

          <dt className="font-medium">
            <Trans comment="Label, on the page of an account in the administration, of whether it has two-factor authentication">
              Two-factor authentication
            </Trans>
          </dt>
          <dd>
            {user.has_two_factor ? (
              <Trans comment="Says that an account has two-factor authentication">On</Trans>
            ) : (
              <Trans comment="Says that an account has no two-factor authentication">Off</Trans>
            )}
          </dd>

          <dt className="font-medium">
            <Trans comment="Label, on the page of an account in the administration, of the organisations its user belongs to">
              Organisations
            </Trans>
          </dt>
          <dd>
            {organizations.length > 0 ? (
              new Intl.ListFormat(i18n.locale, { style: 'long', type: 'conjunction' }).format(organizations)
            ) : (
              <span className="text-fg-muted">
                <Trans comment="Says that the user of an account belongs to no organisation">None</Trans>
              </span>
            )}
          </dd>
        </dl>

        {(can.lock || isLocked || can.promote || can.demote) && (
          <div className="flex flex-wrap gap-3 border-t border-line pt-4">
            {isLocked ? <UnlockButton user={user} /> : can.lock && <LockButton user={user} />}
            {isAdministrator
              ? can.demote && <DemoteButton user={user} />
              : can.promote && <PromoteButton user={user} />}
          </div>
        )}
      </Card>

      <Section
        title={
          <Trans comment="Heading above what the administrators did to an account, such as locking it">History</Trans>
        }
      >
        {events.length === 0 ? (
          <EmptyList>
            <Trans>No administrator has changed this account.</Trans>
          </EmptyList>
        ) : (
          <List>
            {events.map((event) => (
              <li key={event.id} className="flex flex-col gap-1 p-4 text-sm">
                <p>
                  <EventSummary event={event} />
                </p>
                {event.reason && <p className="whitespace-pre-line">{event.reason}</p>}
                <p className={muted}>{moments.format(new Date(event.created_at))}</p>
              </li>
            ))}
          </List>
        )}
      </Section>
    </AppLayout>
  );
}

/** What was done to the account, and by whom. */
function EventSummary({ event }: { event: AccountEvent }) {
  const { administrator } = event;

  switch (event.kind) {
    case 'administrator_added':
      return administrator ? (
        <Trans comment="In the history of an account; {administrator} is the address of the administrator who did it">
          {administrator} made this account an administrator
        </Trans>
      ) : (
        <Trans comment="In the history of an account, when no administrator did it: whoever runs the application did, with a command">
          Made an administrator from the command line
        </Trans>
      );
    case 'administrator_removed':
      return (
        <Trans comment="In the history of an account; {administrator} is the address of the administrator who did it">
          {administrator} took the administrator role back
        </Trans>
      );
    case 'locked':
      return (
        <Trans comment="In the history of an account; {administrator} is the address of the administrator who did it">
          {administrator} locked this account
        </Trans>
      );
    case 'unlocked':
      return (
        <Trans comment="In the history of an account; {administrator} is the address of the administrator who did it">
          {administrator} unlocked this account
        </Trans>
      );
  }
}

function LockButton({ user: { id, email } }: { user: Account }) {
  const { t } = useLingui();

  return (
    <ConfirmDialog
      trigger={
        <Button variant="secondary">
          <Trans comment="Button on the page of an account, in the administration, that opens the dialog to lock it">
            Lock account
          </Trans>
        </Button>
      }
      title={t`Lock this account?`}
      fields={
        <TextField
          name="reason"
          label={t({
            comment: 'Label of the field where an administrator says why they lock an account',
            message: 'Reason',
          })}
          description={t`Kept in the history of the account, which only administrators read.`}
          multiline
          isRequired
        />
      }
      confirmLabel={t({ comment: 'Button that confirms an account should be locked', message: 'Lock account' })}
      action={`/admin/users/${id}/lock`}
      method="post"
      confirmsIdentity
    >
      <Trans comment="{email} is the primary address of the account">
        {email} will be signed out everywhere, and the access tokens of the account will be revoked. Nobody can sign in
        to it until it is unlocked. What it has is kept.
      </Trans>
    </ConfirmDialog>
  );
}

function UnlockButton({ user: { id, email } }: { user: Account }) {
  const { t } = useLingui();

  return (
    <ConfirmDialog
      trigger={
        <Button variant="secondary">
          <Trans comment="Button on the page of a locked account, in the administration, that opens the dialog to unlock it">
            Unlock account
          </Trans>
        </Button>
      }
      title={t`Unlock this account?`}
      confirmLabel={t({ comment: 'Button that confirms an account should be unlocked', message: 'Unlock account' })}
      confirmVariant="primary"
      action={`/admin/users/${id}/lock`}
      method="delete"
      confirmsIdentity
    >
      <Trans comment="{email} is the primary address of the account">
        {email} will be able to sign in again. The access tokens that were revoked stay so.
      </Trans>
    </ConfirmDialog>
  );
}

function PromoteButton({ user: { id, email } }: { user: Account }) {
  const { t } = useLingui();

  return (
    <ConfirmDialog
      trigger={
        <Button variant="secondary">
          <Trans comment="Button on the page of an account, in the administration, that opens the dialog to make its user an administrator of the platform">
            Make administrator
          </Trans>
        </Button>
      }
      title={t`Make this account an administrator?`}
      confirmLabel={t({
        comment: 'Button that confirms the user of an account should become an administrator of the platform',
        message: 'Make administrator',
      })}
      confirmVariant="primary"
      action={`/admin/users/${id}/administrator`}
      method="post"
      confirmsIdentity
    >
      <Trans comment="{email} is the primary address of the account">
        {email} will see every account, lock and unlock them, and make other administrators or take the role back from
        them, yours included. It takes two-factor authentication.
      </Trans>
    </ConfirmDialog>
  );
}

function DemoteButton({ user: { id, email } }: { user: Account }) {
  const { t } = useLingui();

  return (
    <ConfirmDialog
      trigger={
        <Button variant="secondary">
          <Trans comment="Button on the page of the account of an administrator, in the administration, that opens the dialog to take the role back">
            Remove administrator role
          </Trans>
        </Button>
      }
      title={t`Remove the administrator role?`}
      confirmLabel={t({
        comment: 'Button that confirms the user of an account should no longer be an administrator of the platform',
        message: 'Remove role',
      })}
      action={`/admin/users/${id}/administrator`}
      method="delete"
      confirmsIdentity
    >
      <Trans comment="{email} is the primary address of the account">
        {email} will no longer administer the platform. Nothing else changes for the account.
      </Trans>
    </ConfirmDialog>
  );
}
