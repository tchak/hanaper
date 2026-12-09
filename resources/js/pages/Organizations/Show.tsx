import { usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';

import { AddMemberForm } from '../../components/AddMemberForm';
import { Button } from '../../components/Button';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { type Invitation, Invitations } from '../../components/Invitations';
import { Link } from '../../components/Link';
import { EmptyList, List, ListItem } from '../../components/List';
import { RemoveMemberButton } from '../../components/RemoveMemberButton';
import { type RepositoryState, RepositoryStateBadge } from '../../components/RepositoryStateBadge';
import { Section } from '../../components/Section';
import { AppLayout } from '../../layouts/AppLayout';
import type { SharedProps } from '../../types';

interface Member {
  id: string;
  user_id: string;
  email: string;
}

interface Team {
  id: string;
  name: string;
  description: string | null;
}

interface Repository {
  id: string;
  name: string;
  description: string | null;
  state: RepositoryState;
}

interface Props {
  organization: {
    id: string;
    name: string;
    description: string | null;
  };
  members: Member[];
  invitations: Invitation[];
  teams: Team[];
  repositories: Repository[];
}

const muted = 'text-sm text-zinc-600 dark:text-zinc-400';

export default function Show({ organization, members, invitations, teams, repositories }: Props) {
  const { t } = useLingui();
  const { auth } = usePage<SharedProps>().props;
  const { id, name } = organization;

  return (
    <AppLayout title={name}>
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-2">
          <h1 className="text-2xl font-semibold">{name}</h1>
          {organization.description && <p className={`${muted} whitespace-pre-line`}>{organization.description}</p>}
        </div>
        <Link href={`/organizations/${id}/edit`} variant="secondary">
          <Trans comment="Link on the page of an organisation, a team or a repository that opens the form to rename and describe it">
            Edit
          </Trans>
        </Link>
      </div>

      <Section
        title={<Trans comment="Heading above the list of an organisation's teams">Teams</Trans>}
        action={
          <Link href={`/organizations/${id}/teams/create`} variant="secondary">
            <Trans context="button" comment="Link above an organisation's teams that opens the new team form">
              Add team
            </Trans>
          </Link>
        }
      >
        {teams.length === 0 ? (
          <EmptyList>
            <Trans>This organisation has no teams yet.</Trans>
          </EmptyList>
        ) : (
          <List>
            {teams.map((team) => (
              <li key={team.id} className="flex flex-col gap-1 px-4 py-3">
                <Link href={`/teams/${team.id}`} className="self-start">
                  {team.name}
                </Link>
                {team.description && <p className={`${muted} whitespace-pre-line`}>{team.description}</p>}
              </li>
            ))}
          </List>
        )}
      </Section>

      <Section
        title={<Trans comment="Heading above the list of an organisation's repositories">Repositories</Trans>}
        action={
          <Link href={`/organizations/${id}/repositories/create`} variant="secondary">
            <Trans
              context="button"
              comment="Link above an organisation's repositories that opens the new repository form"
            >
              Add repository
            </Trans>
          </Link>
        }
      >
        {repositories.length === 0 ? (
          <EmptyList>
            <Trans>This organisation has no repositories yet.</Trans>
          </EmptyList>
        ) : (
          <List>
            {repositories.map((repository) => (
              <li key={repository.id} className="flex flex-col gap-1 px-4 py-3">
                <span className="flex items-baseline gap-2">
                  <Link href={`/repositories/${repository.id}`}>{repository.name}</Link>
                  <RepositoryStateBadge state={repository.state} />
                </span>
                {repository.description && <p className={`${muted} whitespace-pre-line`}>{repository.description}</p>}
              </li>
            ))}
          </List>
        )}
      </Section>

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
    </AppLayout>
  );
}
