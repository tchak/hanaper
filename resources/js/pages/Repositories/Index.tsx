import { Trans, useLingui } from '@lingui/react/macro';

import { ApplicationsCount } from '../../components/ApplicationsCount';
import { Link } from '../../components/Link';
import { EmptyList, List } from '../../components/List';
import { type RepositoryState, RepositoryStateBadge } from '../../components/RepositoryStateBadge';
import { AppLayout } from '../../layouts/AppLayout';

interface Repository {
  id: string;
  name: string;
  description: string | null;
  state: RepositoryState;
  organization: string;
  /** How many applications were submitted to the user's teams. */
  applications_count: number;
}

interface Props {
  repositories: Repository[];
}

export default function Index({ repositories }: Props) {
  const { t } = useLingui();
  const title = t({
    comment: "Title of the page listing the repositories assigned to the user's teams",
    message: 'Repositories',
  });

  return (
    <AppLayout title={title}>
      <h1 className="text-2xl font-heading">{title}</h1>

      {repositories.length === 0 ? (
        <EmptyList>
          <Trans>None of your teams has a repository yet.</Trans>
        </EmptyList>
      ) : (
        <List>
          {repositories.map((repository) => (
            <li key={repository.id} className="flex flex-col gap-1 p-4">
              <span className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
                <Link href={`/repositories/${repository.id}/applications`}>{repository.name}</Link>
                <span className="text-sm text-fg-muted">{repository.organization}</span>
                <RepositoryStateBadge state={repository.state} />
                <span className="ml-auto">
                  <ApplicationsCount count={repository.applications_count} />
                </span>
              </span>
              {repository.description && (
                <p className="text-sm max-w-prose whitespace-pre-line text-fg-muted">{repository.description}</p>
              )}
            </li>
          ))}
        </List>
      )}
    </AppLayout>
  );
}
