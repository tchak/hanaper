import { Trans, useLingui } from '@lingui/react/macro';

import { Link } from '../../components/Link';
import { EmptyList, List } from '../../components/List';
import { Section } from '../../components/Section';
import { TeamCounts } from '../../components/TeamCounts';
import { type Organization, OrganizationLayout } from '../../layouts/OrganizationLayout';

interface Team {
  id: string;
  name: string;
  description: string | null;
  members_count: number;
  /** How many of the organisation's repositories the team is assigned to. */
  repositories_count: number;
  /** How many applications were submitted to the team, to any of its repositories. */
  applications_count: number;
}

interface Props {
  organization: Organization;
  teams: Team[];
}

export default function Teams({ organization, teams }: Props) {
  const { t } = useLingui();
  const { id, name } = organization;

  return (
    <OrganizationLayout
      organization={organization}
      current="teams"
      title={t({
        comment: "Browser tab title of the page listing an organisation's teams; {name} is the organisation's name",
        message: `Teams of ${name}`,
      })}
    >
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
                <TeamCounts team={team} />
                {team.description && (
                  <p className="text-sm max-w-prose whitespace-pre-line text-fg-muted">{team.description}</p>
                )}
              </li>
            ))}
          </List>
        )}
      </Section>
    </OrganizationLayout>
  );
}
