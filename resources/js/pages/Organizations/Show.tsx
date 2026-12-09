import { usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../../components/Button';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { TextField } from '../../components/TextField';
import { AppLayout } from '../../layouts/AppLayout';
import type { SharedProps } from '../../types';

interface Member {
  id: string;
  user_id: string;
  email: string;
}

interface Invitation {
  id: string;
  email: string;
  expires_at: string;
  expired: boolean;
}

interface Props {
  organization: {
    id: string;
    name: string;
    description: string | null;
  };
  members: Member[];
  invitations: Invitation[];
}

const section = 'flex flex-col gap-3';
const heading = 'text-lg font-semibold';
const list =
  'divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white dark:divide-zinc-800 dark:border-zinc-800 dark:bg-zinc-900';
const row = 'flex items-center justify-between gap-4 px-4 py-3';
const muted = 'text-sm text-zinc-600 dark:text-zinc-400';

export default function Show({ organization, members, invitations }: Props) {
  const { t, i18n } = useLingui();
  const { auth } = usePage<SharedProps>().props;
  const { id, name } = organization;
  const dates = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long' });

  return (
    <AppLayout title={name}>
      <Link href="/organizations" className="self-start text-sm">
        <Trans comment="Link above an organisation's page that goes back to the list of organisations">
          All organisations
        </Trans>
      </Link>

      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-2">
          <h1 className="text-2xl font-semibold">{name}</h1>
          {organization.description && <p className={`${muted} whitespace-pre-line`}>{organization.description}</p>}
        </div>
        <Link href={`/organizations/${id}/edit`} variant="secondary">
          <Trans comment="Link on an organisation's page that opens the form to rename and describe it">Edit</Trans>
        </Link>
      </div>

      <section className={section}>
        <h2 className={heading}>
          <Trans comment="Heading above the list of people who belong to the organisation">Members</Trans>
        </h2>

        <ul className={list}>
          {members.map((member) => {
            const { email } = member;
            const isSelf = member.user_id === auth.user?.id;

            return (
              <li key={member.id} className={row}>
                <span className="flex items-center gap-2 text-sm">
                  {email}
                  {isSelf && (
                    <span className="rounded-full bg-zinc-100 px-2 py-0.5 text-xs text-zinc-600 dark:bg-zinc-800 dark:text-zinc-400">
                      <Trans comment="Badge next to the signed-in user's own entry in the list of members">You</Trans>
                    </span>
                  )}
                </span>

                {members.length > 1 &&
                  (isSelf ? (
                    <ConfirmDialog
                      trigger={
                        <Button variant="secondary">
                          <Trans comment="Button next to the user's own entry in the list of members; removes them from the organisation">
                            Leave
                          </Trans>
                        </Button>
                      }
                      title={t`Leave this organisation?`}
                      confirmLabel={t({
                        comment: 'Button that confirms the user wants to leave the organisation',
                        message: 'Leave organisation',
                      })}
                      action={`/organizations/${id}/memberships/${member.id}`}
                      method="delete"
                    >
                      <Trans comment="{name} is the organisation's name">
                        You will lose access to {name}. Another member can add you again.
                      </Trans>
                    </ConfirmDialog>
                  ) : (
                    <ConfirmDialog
                      trigger={
                        <Button
                          variant="secondary"
                          aria-label={t({
                            comment:
                              "Accessible name of the Remove button in the list of members; {email} is the member's address",
                            message: `Remove ${email}`,
                          })}
                        >
                          <Trans comment="Button next to a member in the list of members; removes them from the organisation">
                            Remove
                          </Trans>
                        </Button>
                      }
                      title={t`Remove this member?`}
                      confirmLabel={t({
                        comment: 'Button that confirms a member should be removed from the organisation',
                        message: 'Remove member',
                      })}
                      action={`/organizations/${id}/memberships/${member.id}`}
                      method="delete"
                    >
                      <Trans comment="{email} is the member's address, {name} the organisation's name">
                        {email} will lose access to {name}.
                      </Trans>
                    </ConfirmDialog>
                  ))}
              </li>
            );
          })}
        </ul>
      </section>

      <section className={section}>
        <h2 className={heading}>
          <Trans context="heading" comment="Heading above the form that adds a member to the organisation">
            Add member
          </Trans>
        </h2>

        <Form
          action={`/organizations/${id}/memberships`}
          method="post"
          resetOnSuccess
          options={{ preserveScroll: true }}
          className="flex flex-col gap-4 rounded-lg border border-zinc-200 bg-white p-6 dark:border-zinc-800 dark:bg-zinc-900"
        >
          {({ processing }) => (
            <>
              <TextField
                label={t({
                  comment: 'Label of the field for the email address of the person to add',
                  message: 'Email',
                })}
                description={t`People with a confirmed account join straight away. Anyone else gets an invitation by email.`}
                name="email"
                type="email"
                isRequired
              />
              <Button type="submit" isPending={processing} className="self-start">
                <Trans context="button" comment="Button that submits the form adding a member to the organisation">
                  Add member
                </Trans>
              </Button>
            </>
          )}
        </Form>
      </section>

      {invitations.length > 0 && (
        <section className={section}>
          <h2 className={heading}>
            <Trans comment="Heading above the list of people invited to the organisation who haven't joined yet">
              Invitations
            </Trans>
          </h2>

          <ul className={list}>
            {invitations.map((invitation) => {
              const { email } = invitation;
              const date = dates.format(new Date(invitation.expires_at));

              return (
                <li key={invitation.id} className={row}>
                  <span className="flex flex-col gap-0.5 text-sm">
                    {email}
                    <span className={muted}>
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

                  <Form
                    action={`/organizations/${id}/invitations/${invitation.id}`}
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
                </li>
              );
            })}
          </ul>
        </section>
      )}
    </AppLayout>
  );
}
