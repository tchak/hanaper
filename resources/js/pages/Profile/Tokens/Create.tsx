import { useLingui } from '@lingui/react/macro';

import { Breadcrumb, Breadcrumbs, ProfileBreadcrumb } from '../../../components/Breadcrumbs';
import { type Choice, NewAccessTokenForm } from '../../../components/profile/NewAccessTokenForm';
import { AppLayout } from '../../../layouts/AppLayout';

interface Props {
  /** The organisations the user belongs to, by name. */
  organizations: { id: string; name: string }[];
  /** The teams the user belongs to, by name. */
  teams: { id: string; name: string; organization: string }[];
  /** The applications the user owns, the latest first. */
  applications: { id: string; repository: string; organization: string; created_at: string }[];
}

export default function Create({ organizations, teams, applications }: Props) {
  const { t, i18n } = useLingui();
  const days = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long' });
  const title = t({
    context: 'page title',
    comment: 'Title of the page that creates an access token',
    message: 'New access token',
  });
  const choices: Record<'organizations' | 'teams' | 'applications', Choice[]> = {
    organizations: organizations.map(({ id, name }) => ({ id, label: name })),
    teams: teams.map(({ id, name, organization }) => ({ id, label: `${name} · ${organization}` })),
    applications: applications.map(({ id, repository, organization, created_at }) => {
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
