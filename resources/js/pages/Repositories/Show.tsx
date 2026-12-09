import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../../components/Button';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { EmptyList, List, ListItem } from '../../components/List';
import { type RepositoryState, RepositoryStateBadge } from '../../components/RepositoryStateBadge';
import { Section } from '../../components/Section';
import { Select, type SelectOption } from '../../components/Select';
import { AppLayout } from '../../layouts/AppLayout';

interface Team {
  id: string;
  name: string;
  description: string | null;
  /** Whether the user may open the team's page: someone here through one team can't open the others. */
  can_view: boolean;
}

interface Props {
  repository: {
    id: string;
    name: string;
    description: string | null;
    state: RepositoryState;
    /** When the repository was last published or reopened. */
    published_at: string | null;
    /** When the repository was last closed. */
    closed_at: string | null;
  };
  organization: {
    id: string;
    name: string;
  };
  teams: Team[];
  /** The organization's teams that aren't assigned yet. Empty for those who can't assign them. */
  available_teams: SelectOption[];
  /** Members of the organization manage the repository; members of its teams only see it. */
  can: {
    update: boolean;
    /** Publish a draft, or reopen a closed repository. */
    publish: boolean;
    close: boolean;
  };
}

const muted = 'text-sm text-zinc-600 dark:text-zinc-400';
const card = 'rounded-lg border border-zinc-200 bg-white p-6 dark:border-zinc-800 dark:bg-zinc-900';

export default function Show({ repository, organization, teams, available_teams, can }: Props) {
  const { t, i18n } = useLingui();
  const { id, name, state } = repository;
  const organizationName = organization.name;
  const dates = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long' });
  const publishedOn = repository.published_at && dates.format(new Date(repository.published_at));
  const closedOn = repository.closed_at && dates.format(new Date(repository.closed_at));

  return (
    <AppLayout title={name}>
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-2">
          {can.update ? (
            <Link href={`/organizations/${organization.id}`} className="self-start text-sm">
              {organizationName}
            </Link>
          ) : (
            <span className={muted}>{organizationName}</span>
          )}
          <h1 className="text-2xl font-semibold">{name}</h1>
          <p className={`${muted} flex items-center gap-2`}>
            <RepositoryStateBadge state={state} />
            {state === 'published' && publishedOn && (
              <Trans comment="Next to the state of a published repository; {publishedOn} is the day it was last published or reopened">
                since {publishedOn}
              </Trans>
            )}
            {state === 'closed' && closedOn && (
              <Trans comment="Next to the state of a closed repository; {closedOn} is the day it was last closed">
                since {closedOn}
              </Trans>
            )}
          </p>
          {repository.description && <p className={`${muted} whitespace-pre-line`}>{repository.description}</p>}
        </div>
        <div className="flex items-center gap-3">
          {can.publish &&
            (state === 'closed' ? (
              <ConfirmDialog
                trigger={
                  <Button>
                    <Trans comment="Button on a closed repository's page that publishes it again">Reopen</Trans>
                  </Button>
                }
                title={t`Reopen this repository?`}
                confirmLabel={t({
                  comment: 'Button that confirms a closed repository should be published again',
                  message: 'Reopen repository',
                })}
                confirmVariant="primary"
                action={`/repositories/${id}/publication`}
                method="post"
              >
                <Trans comment="{name} is the repository's name">{name} will be published again.</Trans>
              </ConfirmDialog>
            ) : (
              <ConfirmDialog
                trigger={
                  <Button>
                    <Trans comment="Button on a draft repository's page that publishes it">Publish</Trans>
                  </Button>
                }
                title={t`Publish this repository?`}
                confirmLabel={t({
                  comment: 'Button that confirms a draft repository should be published',
                  message: 'Publish repository',
                })}
                confirmVariant="primary"
                action={`/repositories/${id}/publication`}
                method="post"
              >
                <Trans comment="{name} is the repository's name">
                  Once published, {name} can't go back to being a draft, and has to be closed before it can be deleted.
                </Trans>
              </ConfirmDialog>
            ))}
          {can.close && (
            <ConfirmDialog
              trigger={
                <Button variant="secondary">
                  <Trans comment="Button on a published repository's page that closes it; a verb">Close</Trans>
                </Button>
              }
              title={t`Close this repository?`}
              confirmLabel={t({
                comment: 'Button that confirms a published repository should be closed',
                message: 'Close repository',
              })}
              confirmVariant="primary"
              action={`/repositories/${id}/closure`}
              method="post"
            >
              <Trans comment="{name} is the repository's name">{name} will be closed. You can reopen it later.</Trans>
            </ConfirmDialog>
          )}
          {can.update && (
            <Link href={`/repositories/${id}/edit`} variant="secondary">
              <Trans comment="Link on the page of an organisation, a team or a repository that opens the form to rename and describe it">
                Edit
              </Trans>
            </Link>
          )}
        </div>
      </div>

      <Section title={<Trans comment="Heading above the list of teams assigned to a repository">Teams</Trans>}>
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
                    {team.can_view ? (
                      <Link href={`/teams/${team.id}`} className="self-start">
                        {teamName}
                      </Link>
                    ) : (
                      <span className="font-medium">{teamName}</span>
                    )}
                    {team.description && <span className={`${muted} whitespace-pre-line`}>{team.description}</span>}
                  </span>

                  {can.update && (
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
      </Section>

      {can.update && (
        <Section
          title={
            <Trans context="heading" comment="Heading above the form that assigns a team to a repository">
              Add team
            </Trans>
          }
        >
          {available_teams.length === 0 ? (
            <p className={`${card} ${muted}`}>
              <Trans comment="{organizationName} is the organisation's name">
                There is no other team in {organizationName} to assign.
              </Trans>
            </p>
          ) : (
            <Form
              action={`/repositories/${id}/teams`}
              method="post"
              resetOnSuccess
              options={{ preserveScroll: true }}
              className={`${card} flex flex-col gap-4`}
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
          )}
        </Section>
      )}
    </AppLayout>
  );
}
