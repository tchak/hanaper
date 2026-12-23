import { useLingui } from '@lingui/react/macro';

import { Breadcrumb, Breadcrumbs, ProfileBreadcrumb } from '../../../components/Breadcrumbs';
import { type KindChoices, NewAccessTokenForm } from '../../../components/profile/NewAccessTokenForm';
import type { Kind } from '../../../components/profile/tokenScopes';
import { AppLayout } from '../../../layouts/AppLayout';
import { useDates } from '../../../useDates';

interface Props {
  /** The organisations the user belongs to, by name. */
  organizations: { id: string; name: string }[];
  /** The teams the user belongs to, by name. */
  teams: { id: string; name: string; organization: string }[];
  /** The applications the user owns, the latest first. */
  applications: { id: string; repository: string; organization: string; created_at: string }[];
  /** The repositories the user reaches each way: those they manage, review, and have applications on. */
  repositories: Record<Kind, Repository[]>;
}

interface Repository {
  id: string;
  name: string;
  organization: string;
}

export default function Create({ organizations, teams, applications, repositories }: Props) {
  const { t } = useLingui();
  const days = useDates({ dateStyle: 'long' });
  const title = t({
    context: 'page title',
    comment: 'Title of the page that creates an access token',
    message: 'New access token',
  });
  const repositoryChoices = (kind: Kind) =>
    repositories[kind].map(({ id, name, organization }) => ({ id, label: `${name} · ${organization}` }));
  const choices: Record<Kind, KindChoices> = {
    organizations: {
      picked: organizations.map(({ id, name }) => ({ id, label: name })),
      repositories: repositoryChoices('organizations'),
    },
    teams: {
      picked: teams.map(({ id, name, organization }) => ({ id, label: `${name} · ${organization}` })),
      repositories: repositoryChoices('teams'),
    },
    applications: {
      picked: applications.map(({ id, repository, organization, created_at }) => {
        const startedOn = days.format(new Date(created_at));

        return {
          id,
          label: t({
            comment:
              "An application a token may reach: its form, its organisation and when it was started, as in 'Grant · Acme · Started on 11 December 2026'",
            message: `${repository} · ${organization} · Started on ${startedOn}`,
          }),
        };
      }),
      repositories: repositoryChoices('applications'),
    },
  };

  return (
    <AppLayout
      title={title}
      breadcrumbs={
        <Breadcrumbs>
          <ProfileBreadcrumb />
          <Breadcrumb href="/profile/tokens">{t`Access tokens`}</Breadcrumb>
          <Breadcrumb>{title}</Breadcrumb>
        </Breadcrumbs>
      }
    >
      <h1 className="text-2xl font-heading">{title}</h1>

      <NewAccessTokenForm choices={choices} />
    </AppLayout>
  );
}
