import { usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';

import { AddMemberForm } from '../../components/AddMemberForm';
import { Badge } from '../../components/Badge';
import { Breadcrumb, Breadcrumbs } from '../../components/Breadcrumbs';
import { Button } from '../../components/Button';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { type Invitation, Invitations } from '../../components/Invitations';
import { List, ListItem } from '../../components/List';
import { Section } from '../../components/Section';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';
import type { SharedProps } from '../../types';

interface Owner {
  id: string;
  user_id: string;
  email: string;
}

interface Props {
  application: { id: string };
  /** The repository the application was made to. */
  repository: { name: string };
  organization: { name: string };
  owners: Owner[];
  invitations: Invitation[];
}

/** The people who own an application together, as equals: any of them invites, cancels and removes. */
export default function Owners({ application, repository, organization, owners, invitations }: Props) {
  const { t } = useLingui();
  const { auth } = usePage<SharedProps>().props;
  const { id } = application;
  const { name } = repository;

  return (
    <AppLayout
      title={t({
        comment:
          'Browser tab title of the page listing the owners of an application; {name} is the repository the application was made to',
        message: `Owners of the application to ${name}`,
      })}
      breadcrumbs={
        <Breadcrumbs>
          <Breadcrumb href="/applications">
            <Trans comment="Breadcrumb leading to the list of what the user has applied for, such as jobs or grants; not software">
              Applications
            </Trans>
          </Breadcrumb>
          <Breadcrumb href={`/applications/${id}`} isName>
            {name}
          </Breadcrumb>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page listing the people who own an application">Owners</Trans>
          </Breadcrumb>
        </Breadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <span className={muted}>{organization.name}</span>
        <h1 className="text-2xl font-heading">
          <Trans comment="Heading of the page listing the people who own an application">Owners</Trans>
        </h1>
        <p className={`${muted} max-w-prose`}>
          <Trans>The owners of an application fill it in, submit it and follow its review together.</Trans>
        </p>
      </div>

      <Section title={<Trans comment="Heading above the list of people who own an application">Owners</Trans>}>
        <List>
          {owners.map((owner) => {
            const { email } = owner;
            const isSelf = owner.user_id === auth.user?.id;
            const action = `/applications/${id}/ownerships/${owner.id}`;

            return (
              <ListItem key={owner.id}>
                <span className="flex items-center gap-2 text-sm">
                  {email}
                  {isSelf && (
                    <Badge>
                      <Trans comment="Badge next to the signed-in user's own entry in a list of members">You</Trans>
                    </Badge>
                  )}
                </span>

                {owners.length > 1 &&
                  (isSelf ? (
                    <ConfirmDialog
                      trigger={
                        <Button variant="secondary">
                          <Trans comment="Button next to the user's own entry in the list of an application's owners; gives up owning it">
                            Leave
                          </Trans>
                        </Button>
                      }
                      title={t`Leave this application?`}
                      confirmLabel={t({
                        comment: 'Button that confirms the user no longer wants to own the application',
                        message: 'Leave application',
                      })}
                      action={action}
                      method="delete"
                    >
                      <Trans>You will lose access to this application. Another owner can invite you again.</Trans>
                    </ConfirmDialog>
                  ) : (
                    <ConfirmDialog
                      trigger={
                        <Button
                          variant="secondary"
                          aria-label={t({
                            comment:
                              "Accessible name of the Remove button in the list of an application's owners; {email} is the owner's address",
                            message: `Remove ${email}`,
                          })}
                        >
                          <Trans comment="Button next to an owner in the list of an application's owners; takes the application away from them">
                            Remove
                          </Trans>
                        </Button>
                      }
                      title={t`Remove this owner?`}
                      confirmLabel={t({
                        comment: 'Button that confirms an owner should be removed from an application',
                        message: 'Remove owner',
                      })}
                      action={action}
                      method="delete"
                    >
                      <Trans comment="{email} is the owner's address">
                        {email} will lose access to this application.
                      </Trans>
                    </ConfirmDialog>
                  ))}
              </ListItem>
            );
          })}
        </List>
      </Section>

      <AddMemberForm
        action={`/applications/${id}/ownerships`}
        title={
          <Trans context="heading" comment="Heading above the form that invites someone to own an application">
            Add owner
          </Trans>
        }
        submitLabel={
          <Trans context="button" comment="Button that submits the form inviting someone to own an application">
            Add owner
          </Trans>
        }
        description={t`They get an invitation by email, and own the application with you once they accept it.`}
      />

      <Invitations invitations={invitations} action={`/applications/${id}/invitations`} />
    </AppLayout>
  );
}
