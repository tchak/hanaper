import { usePage } from '@inertiajs/react';
import { Trans } from '@lingui/react/macro';

import { AddMemberForm } from '../../components/AddMemberForm';
import { Badge } from '../../components/Badge';
import { Breadcrumb, Breadcrumbs, TeamBreadcrumbs } from '../../components/Breadcrumbs';
import { type Invitation, Invitations } from '../../components/Invitations';
import { Link } from '../../components/Link';
import { EmptyList, List, ListItem } from '../../components/List';
import { RemoveMemberButton } from '../../components/RemoveMemberButton';
import { Section } from '../../components/Section';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';
import type { SharedProps } from '../../types';

interface Member {
  id: string;
  user_id: string;
  email: string;
}

interface Props {
  team: {
    id: string;
    name: string;
    description: string | null;
  };
  organization: {
    id: string;
    name: string;
  };
  members: Member[];
  invitations: Invitation[];
  /** Whether a repository relies on the team for its reviews, which keeps its last member from being removed. */
  must_keep_a_member: boolean;
  /** Members of the organization manage the team; the team's own members only see it. */
  can: { update: boolean };
}

export default function Show({ team, organization, members, invitations, must_keep_a_member, can }: Props) {
  const { auth } = usePage<SharedProps>().props;
  const { id, name } = team;
  const keepsLastMember = must_keep_a_member && members.length === 1;

  return (
    <AppLayout
      title={name}
      breadcrumbs={
        can.update ? (
          <TeamBreadcrumbs organization={organization} team={team} />
        ) : (
          <Breadcrumbs>
            <Breadcrumb href="/teams">
              <Trans comment="Breadcrumb leading to the list of the teams the user belongs to">Teams</Trans>
            </Breadcrumb>
            <Breadcrumb isName>{name}</Breadcrumb>
          </Breadcrumbs>
        )
      }
    >
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-2">
          {/* Its members can't open their organisation's pages, which its managers have the trail to. */}
          {!can.update && <span className={muted}>{organization.name}</span>}
          <h1 className="text-2xl font-heading">{name}</h1>
          {team.description && <p className={`${muted} max-w-prose whitespace-pre-line`}>{team.description}</p>}
        </div>
        {can.update && (
          <Link href={`/teams/${id}/edit`} variant="secondary">
            <Trans comment="Link on the page of an organisation, a team or a repository that opens the form to rename and describe it">
              Edit
            </Trans>
          </Link>
        )}
      </div>

      <Section
        title={
          <Trans comment="Heading above the list of people who belong to an organisation or a team">Members</Trans>
        }
      >
        {members.length === 0 ? (
          <EmptyList>
            <Trans>This team has no members yet.</Trans>
          </EmptyList>
        ) : (
          <List>
            {members.map((member) => {
              const { email } = member;

              return (
                <ListItem key={member.id}>
                  <span className="flex items-center gap-2 text-sm">
                    {email}
                    {member.user_id === auth.user?.id && (
                      <Badge>
                        <Trans comment="Badge next to the signed-in user's own entry in a list of members">You</Trans>
                      </Badge>
                    )}
                  </span>

                  {can.update && !keepsLastMember && (
                    <RemoveMemberButton email={email} action={`/teams/${id}/memberships/${member.id}`}>
                      <Trans comment="{email} is the member's address, {name} the team's name">
                        {email} will no longer be a member of the {name} team.
                      </Trans>
                    </RemoveMemberButton>
                  )}
                </ListItem>
              );
            })}
          </List>
        )}
        {can.update && keepsLastMember && (
          <p className={muted}>
            <Trans>
              A repository that is no longer a draft relies on this team to review its applications, so its last member
              can't be removed.
            </Trans>
          </p>
        )}
      </Section>

      {can.update && (
        <>
          <AddMemberForm action={`/teams/${id}/memberships`} />
          <Invitations invitations={invitations} action={`/teams/${id}/invitations`} />
        </>
      )}
    </AppLayout>
  );
}
