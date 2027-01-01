import { Trans } from '@lingui/react/macro';

import { type ApplicationState, ApplicationStateBadge } from '../../components/ApplicationStateBadge';
import { Badge } from '../../components/Badge';
import { Link } from '../../components/Link';
import { EmptyList, List } from '../../components/List';
import { type Paginated, Pagination } from '../../components/Pagination';
import { type ReceivedInvitation, ReceivedInvitations } from '../../components/ReceivedInvitations';
import { ShortId } from '../../components/ShortId';
import { AppLayout } from '../../layouts/AppLayout';
import { useDates } from '../../useDates';

interface Application {
  id: string;
  /** What people name it by. */
  short_id: string;
  state: ApplicationState;
  created_at: string;
  /** Whether it was made to a draft repository, which deletes it once it is published. */
  is_test: boolean;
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
  title: string;
  /** The user's applications, the latest first, a page at a time. */
  applications: Paginated<Application>;
  /** The invitations to own an application with its owners waiting for the user to answer them. */
  invitations: Invitation[];
}

export default function Index({ title, applications, invitations }: Props) {
  const dates = useDates({ dateStyle: 'long' });

  return (
    <AppLayout>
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
                  <ShortId id={application.short_id} />
                  <ApplicationStateBadge state={application.state} />
                  {application.is_test && (
                    <Badge tone="warning">
                      <Trans comment="Marks an application, in the user's list, that was made to try out a repository that isn't published yet">
                        Test
                      </Trans>
                    </Badge>
                  )}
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
