import { Trans, useLingui } from '@lingui/react/macro';

import { type ApplicationState, ApplicationStateBadge } from '../../components/ApplicationStateBadge';
import { Link } from '../../components/Link';
import { EmptyList, List } from '../../components/List';
import { type Paginated, Pagination } from '../../components/Pagination';
import { type ReceivedInvitation, ReceivedInvitations } from '../../components/ReceivedInvitations';
import { AppLayout } from '../../layouts/AppLayout';
import { useDates } from '../../useDates';

interface Application {
  id: string;
  state: ApplicationState;
  created_at: string;
  /** The name of the repository the application was made to. */
  repository: string;
  organization: string;
}

interface Invitation extends Omit<ReceivedInvitation, 'name' | 'url'> {
  application_id: string;
  /** The name of the repository the application is made to. */
  repository: string;
  organization: string;
}

interface Props {
  /** The user's applications, the latest first, a page at a time. */
  applications: Paginated<Application>;
  /** The invitations to own an application with its owners waiting for the user to answer them. */
  invitations: Invitation[];
}

export default function Index({ applications, invitations }: Props) {
  const { t } = useLingui();
  const dates = useDates({ dateStyle: 'long' });
  const title = t({
    comment: 'Title of the page listing what the user has applied for, such as jobs or grants; not software',
    message: 'Applications',
  });

  return (
    <AppLayout title={title}>
      <h1 className="text-2xl font-heading">{title}</h1>

      <ReceivedInvitations
        invitations={invitations.map(({ application_id, repository, ...invitation }) => ({
          ...invitation,
          name: repository,
          url: `/applications/${application_id}/invitations/${invitation.id}`,
        }))}
      />

      {applications.total === 0 ? (
        <EmptyList>
          <Trans>You have not started any application yet.</Trans>
        </EmptyList>
      ) : (
        <List>
          {applications.data.map((application) => {
            const startedOn = dates.format(new Date(application.created_at));

            return (
              <li key={application.id} className="flex flex-col gap-1 p-4">
                <span className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
                  <Link href={`/applications/${application.id}`}>{application.repository}</Link>
                  <span className="text-sm text-fg-muted">{application.organization}</span>
                  <ApplicationStateBadge state={application.state} />
                </span>
                <p className="text-sm text-fg-muted">
                  <Trans comment="Under an application in the user's list; {startedOn} is the day they started it">
                    Started on {startedOn}
                  </Trans>
                </p>
              </li>
            );
          })}
        </List>
      )}

      <Pagination page={applications} />
    </AppLayout>
  );
}
