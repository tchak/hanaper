import { Trans, useLingui } from '@lingui/react/macro';

import { Link } from '../../components/Link';
import { EmptyList, List } from '../../components/List';
import { type ReceivedInvitation, ReceivedInvitations } from '../../components/ReceivedInvitations';
import { TeamCounts } from '../../components/TeamCounts';
import { AppLayout } from '../../layouts/AppLayout';

interface Team {
  id: string;
  name: string;
  description: string | null;
  organization: string;
  members_count: number;
  /** How many repositories the team is assigned to. */
  repositories_count: number;
  /** How many applications were submitted to the team, to any of its repositories. */
  applications_count: number;
}

interface Invitation extends Omit<ReceivedInvitation, 'name' | 'url'> {
  team: { id: string; name: string };
  organization: string;
}

interface Props {
  teams: Team[];
  /** The invitations to join a team waiting for the user to answer them. */
  invitations: Invitation[];
}

export default function Index({ teams, invitations }: Props) {
  const { t } = useLingui();
  const title = t({ comment: 'Title of the page listing the teams the user belongs to', message: 'Teams' });

  return (
    <AppLayout title={title}>
      <h1 className="text-2xl font-heading">{title}</h1>

      <ReceivedInvitations
        invitations={invitations.map(({ team, ...invitation }) => ({
          ...invitation,
          name: team.name,
          url: `/teams/${team.id}/invitations/${invitation.id}`,
        }))}
      />

      {teams.length === 0 ? (
        <EmptyList>
          <Trans>You are not a member of any team yet.</Trans>
        </EmptyList>
      ) : (
        <List>
          {teams.map((team) => (
            <li key={team.id} className="flex flex-col gap-1 p-4">
              <span className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
                <Link href={`/teams/${team.id}`}>{team.name}</Link>
                <span className="text-sm text-fg-muted">{team.organization}</span>
              </span>
              <TeamCounts team={team} />
              {team.description && (
                <p className="text-sm max-w-prose whitespace-pre-line text-fg-muted">{team.description}</p>
              )}
            </li>
          ))}
        </List>
      )}
    </AppLayout>
  );
}
