import { Trans, useLingui } from '@lingui/react/macro';

import { ApplicationsCount } from '../../components/ApplicationsCount';
import { Badge } from '../../components/Badge';
import { Breadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { EmptyList, List, ListItem } from '../../components/List';
import { MembersCount } from '../../components/MembersCount';
import { RoutingRules } from '../../components/routing/RoutingRules';
import type { RoutingRule } from '../../components/routing/types';
import type { SetOptions } from '../../components/schema/conditionWording';
import { Section } from '../../components/Section';
import { Select, type SelectOption } from '../../components/Select';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';

interface Team {
  id: string;
  name: string;
  description: string | null;
  members_count: number;
  /** Whether submitted applications go to the team. The default team comes first. */
  is_default: boolean;
  /** How many applications to the repository were submitted to the team. */
  applications_count: number;
  /** False for the default team, and for a team that has applications. */
  can_remove: boolean;
  /** False for the default team, and for a team without members once the repository is no longer a draft. */
  can_make_default: boolean;
  /** Whether it can be given a condition that sends applications to it: false for a team that has one. */
  can_be_routed_to: boolean;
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
  /** The teams assigned to the repository, the default one first. */
  teams: Team[];
  /** What sends applications to the teams that have a condition, in the order they are gone through. */
  routing_rules: RoutingRule[];
  /** Whether there was too much to compare for all the overlaps between the conditions to be told. */
  has_unchecked_overlaps: boolean;
  /** What the options that the conditions name are called, for those an option set keeps. */
  set_options: SetOptions;
  /** The organization's teams that aren't assigned yet. */
  available_teams: SelectOption[];
}

export default function Teams({
  repository,
  organization,
  teams,
  routing_rules,
  has_unchecked_overlaps,
  set_options,
  available_teams,
}: Props) {
  const { t } = useLingui();
  const { id, name } = repository;
  const organizationName = organization.name;
  const isRouted = routing_rules.length > 0;

  return (
    <AppLayout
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
            const hasCondition = routing_rules.some((rule) => rule.team.id === team.id);

            return (
              <ListItem key={team.id}>
                <span className="flex flex-col gap-1 text-sm">
                  <span className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
                    <Link href={`/teams/${team.id}`}>{teamName}</Link>
                    {team.is_default && (
                      <Badge tone="info">
                        <Trans comment="Badge next to the team of a repository that submitted applications go to">
                          Default
                        </Trans>
                      </Badge>
                    )}
                    <MembersCount count={team.members_count} />
                    {team.applications_count > 0 && <ApplicationsCount count={team.applications_count} />}
                  </span>
                  {team.description && (
                    <span className={`${muted} max-w-prose whitespace-pre-line`}>{team.description}</span>
                  )}
                </span>

                <span className="flex flex-wrap gap-2">
                  {team.can_be_routed_to && (
                    <Link
                      href={`/repositories/${id}/teams/${team.id}/routing-rule/edit`}
                      variant="secondary"
                      aria-label={t({
                        comment:
                          "Accessible name of the Set a condition link in a repository's list of teams; {teamName} is the team's name",
                        message: `Set the condition of ${teamName}`,
                      })}
                    >
                      <Trans comment="Link next to a team in a repository's list of teams, to the page that says which applications go to it, by their answers">
                        Set a condition
                      </Trans>
                    </Link>
                  )}
                  {team.can_make_default && (
                    <ConfirmDialog
                      trigger={
                        <Button
                          variant="secondary"
                          aria-label={t({
                            comment:
                              "Accessible name of the Make default button in a repository's list of teams; {teamName} is the team's name",
                            message: `Make ${teamName} the default team`,
                          })}
                        >
                          <Trans comment="Button next to a team in a repository's list of teams; makes it the team submitted applications go to">
                            Make default
                          </Trans>
                        </Button>
                      }
                      title={t`Make this team the default?`}
                      confirmLabel={t({
                        comment: 'Button that confirms a team should become the one submitted applications go to',
                        message: 'Make default',
                      })}
                      confirmVariant="primary"
                      action={`/repositories/${id}/default-team`}
                      method="put"
                      fields={<input type="hidden" name="team_id" value={team.id} />}
                    >
                      {isRouted ? (
                        <Trans comment="{teamName} is the team's name, {name} the repository's name">
                          The applications to {name} that meet no team's condition will go to the {teamName} team once
                          they are submitted, or corrected by their applicants.
                        </Trans>
                      ) : (
                        <Trans comment="{teamName} is the team's name, {name} the repository's name">
                          The applications submitted to {name} from now on will go to the {teamName} team. Those already
                          submitted stay with their team.
                        </Trans>
                      )}
                    </ConfirmDialog>
                  )}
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
                      {hasCondition && (
                        <>
                          {' '}
                          <Trans comment="Follows what removing a team from a repository does, when some applications are sent to it by their answers">
                            Its condition is removed too.
                          </Trans>
                        </>
                      )}
                    </ConfirmDialog>
                  )}
                </span>
              </ListItem>
            );
          })}
        </List>
      )}

      {teams.length > 0 && (
        <p className={muted}>
          {isRouted ? (
            <Trans>
              Submitted applications that meet no team's condition go to the default team, which can't be removed: make
              another team the default first.
            </Trans>
          ) : (
            <Trans>
              Submitted applications go to the default team, which can't be removed: make another team the default
              first.
            </Trans>
          )}
        </p>
      )}

      {teams.some((team) => !team.is_default && team.applications_count > 0) && (
        <p className={muted}>
          <Trans>A team that has applications assigned to it can't be removed.</Trans>
        </p>
      )}

      {teams.some((team) => !team.is_default && !team.can_make_default) && (
        <p className={muted}>
          <Trans>
            A repository that is no longer a draft needs a default team with at least one member, so a team without
            members can't be made the default.
          </Trans>
        </p>
      )}

      {isRouted && (
        <Section
          title={
            <Trans comment="Heading above the list of the conditions that send the applications to a repository to its teams">
              Conditions
            </Trans>
          }
        >
          <p className={`${muted} max-w-prose`}>
            <Trans>
              An application goes to the team of the first condition that its answers meet. It is sent again, by its new
              answers, when its applicant corrects it.
            </Trans>
          </p>
          <RoutingRules
            repositoryId={id}
            rules={routing_rules}
            hasUncheckedOverlaps={has_unchecked_overlaps}
            setOptions={set_options}
          />
        </Section>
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
