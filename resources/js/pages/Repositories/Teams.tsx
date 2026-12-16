import { Trans, useLingui } from '@lingui/react/macro';

import { Breadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { EmptyList, List, ListItem } from '../../components/List';
import { MembersCount } from '../../components/MembersCount';
import { Section } from '../../components/Section';
import { Select, type SelectOption } from '../../components/Select';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';

interface Team {
  id: string;
  name: string;
  description: string | null;
  members_count: number;
  /** Whether applications to the repository were submitted to the team. */
  has_applications: boolean;
  /** False for a team that has applications, and for the one a repository that is no longer a draft can't do without. */
  can_remove: boolean;
}

interface Props {
  repository: {
    id: string;
    name: string;
  };
  organization: {
    id: string;
    name: string;
  };
  /** The teams assigned to the repository. */
  teams: Team[];
  /** The organization's teams that aren't assigned yet. */
  available_teams: SelectOption[];
}

export default function Teams({ repository, organization, teams, available_teams }: Props) {
  const { t } = useLingui();
  const { id, name } = repository;
  const organizationName = organization.name;

  return (
    <AppLayout
      title={t({
        comment:
          "Browser tab title of the page listing the teams assigned to a repository; {name} is the repository's name",
        message: `Teams of ${name}`,
      })}
      breadcrumbs={
        <RepositoryBreadcrumbs organization={organization} repository={repository}>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page listing the teams assigned to a repository">Teams</Trans>
          </Breadcrumb>
        </RepositoryBreadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">
          <Trans comment="Title of the page listing the teams assigned to a repository">Teams</Trans>
        </h1>
        <p className={muted}>
          <Trans comment="{name} is the repository's name">
            The members of these teams review the applications submitted to {name}.
          </Trans>
        </p>
      </div>

      {teams.length === 0 ? (
        <EmptyList>
          <Trans>No team is assigned to this repository yet.</Trans>
        </EmptyList>
      ) : (
        <List>
          {teams.map((team) => {
            const teamName = team.name;

            return (
              <ListItem key={team.id}>
                <span className="flex flex-col gap-1 text-sm">
                  <span className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
                    <Link href={`/teams/${team.id}`}>{teamName}</Link>
                    <MembersCount count={team.members_count} />
                  </span>
                  {team.description && (
                    <span className={`${muted} max-w-prose whitespace-pre-line`}>{team.description}</span>
                  )}
                </span>

                {team.can_remove && (
                  <ConfirmDialog
                    trigger={
                      <Button
                        variant="secondary"
                        aria-label={t({
                          comment:
                            "Accessible name of the Remove button in a repository's list of teams; {teamName} is the team's name",
                          message: `Remove ${teamName}`,
                        })}
                      >
                        <Trans comment="Button next to a team in a repository's list of teams; stops the team from being assigned to the repository">
                          Remove
                        </Trans>
                      </Button>
                    }
                    title={t`Remove this team?`}
                    confirmLabel={t({
                      comment: 'Button that confirms a team should no longer be assigned to a repository',
                      message: 'Remove team',
                    })}
                    action={`/repositories/${id}/teams/${team.id}`}
                    method="delete"
                  >
                    <Trans comment="{teamName} is the team's name, {name} the repository's name">
                      The {teamName} team will no longer be assigned to {name}. Its members lose access unless they
                      belong to another assigned team.
                    </Trans>
                  </ConfirmDialog>
                )}
              </ListItem>
            );
          })}
        </List>
      )}

      {teams.some((team) => team.has_applications) && (
        <p className={muted}>
          <Trans>A team that has applications assigned to it can't be removed.</Trans>
        </p>
      )}

      {teams.some((team) => !team.can_remove && !team.has_applications) && (
        <p className={muted}>
          <Trans>
            A repository that is no longer a draft must keep at least one team with a member, so the only such team
            can't be removed.
          </Trans>
        </p>
      )}

      <Section
        title={
          <Trans context="heading" comment="Heading above the form that assigns a team to a repository">
            Add team
          </Trans>
        }
      >
        {available_teams.length === 0 ? (
          <Card className="max-w-2xl">
            <p className={muted}>
              <Trans comment="{organizationName} is the organisation's name">
                There is no other team in {organizationName} to assign.
              </Trans>
            </p>
          </Card>
        ) : (
          <Card className="max-w-2xl">
            <Form
              action={`/repositories/${id}/teams`}
              method="post"
              resetOnSuccess
              options={{ preserveScroll: true }}
              className="flex flex-col gap-4"
            >
              {({ processing }) => (
                <>
                  <Select
                    label={t({
                      comment: 'Label of the field that picks the team to assign to a repository',
                      message: 'Team',
                    })}
                    placeholder={t({
                      comment: 'Placeholder of the field that picks the team to assign to a repository',
                      message: 'Choose a team',
                    })}
                    name="team_id"
                    options={available_teams}
                    isRequired
                  />
                  <Button type="submit" isPending={processing} className="self-start">
                    <Trans context="button" comment="Button that assigns the chosen team to a repository">
                      Add team
                    </Trans>
                  </Button>
                </>
              )}
            </Form>
          </Card>
        )}
      </Section>
    </AppLayout>
  );
}
