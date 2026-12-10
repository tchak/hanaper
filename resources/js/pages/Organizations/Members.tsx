import { usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';

import { AddMemberForm } from '../../components/AddMemberForm';
import { Button } from '../../components/Button';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { type Invitation, Invitations } from '../../components/Invitations';
import { List, ListItem } from '../../components/List';
import { RemoveMemberButton } from '../../components/RemoveMemberButton';
import { Section } from '../../components/Section';
import { type Organization, OrganizationLayout } from '../../layouts/OrganizationLayout';
import type { SharedProps } from '../../types';

interface Member {
  id: string;
  user_id: string;
  email: string;
}

interface Props {
  organization: Organization;
  members: Member[];
  invitations: Invitation[];
}

export default function Members({ organization, members, invitations }: Props) {
  const { t } = useLingui();
  const { auth } = usePage<SharedProps>().props;
  const { id, name } = organization;

  return (
    <OrganizationLayout
      organization={organization}
      current="members"
      title={t({
        comment: "Browser tab title of the page listing an organisation's members; {name} is the organisation's name",
        message: `Members of ${name}`,
      })}
    >
      <Section
        title={
          <Trans comment="Heading above the list of people who belong to an organisation or a team">Members</Trans>
        }
      >
        <List>
          {members.map((member) => {
            const { email } = member;
            const isSelf = member.user_id === auth.user?.id;
            const action = `/organizations/${id}/memberships/${member.id}`;

            return (
              <ListItem key={member.id}>
                <span className="flex items-center gap-2 text-sm">
                  {email}
                  {isSelf && (
                    <span className="rounded-full bg-zinc-100 px-2 py-0.5 text-xs text-zinc-600 dark:bg-zinc-800 dark:text-zinc-400">
                      <Trans comment="Badge next to the signed-in user's own entry in a list of members">You</Trans>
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
                      action={action}
                      method="delete"
                    >
                      <Trans comment="{name} is the organisation's name">
                        You will lose access to {name}. Another member can add you again.
                      </Trans>
                    </ConfirmDialog>
                  ) : (
                    <RemoveMemberButton email={email} action={action}>
                      <Trans comment="{email} is the member's address, {name} the organisation's name">
                        {email} will lose access to {name}.
                      </Trans>
                    </RemoveMemberButton>
                  ))}
              </ListItem>
            );
          })}
        </List>
      </Section>

      <AddMemberForm action={`/organizations/${id}/memberships`} />

      <Invitations invitations={invitations} action={`/organizations/${id}/invitations`} />
    </OrganizationLayout>
  );
}
