import { Trans } from '@lingui/react/macro';

import { Breadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { ClosingForm } from '../../components/ClosingForm';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  title: string;
  repository: {
    id: string;
    name: string;
    /** Whether the drafts started before the repository closed can still be submitted once it is. */
    accepts_drafts_once_closed: boolean;
  };
  organization: {
    id: string;
    name: string;
  };
}

export default function Closing({ title, repository, organization }: Props) {
  return (
    <AppLayout
      breadcrumbs={
        <RepositoryBreadcrumbs organization={organization} repository={repository}>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page where how a repository closes is set; a noun">Closing</Trans>
          </Breadcrumb>
        </RepositoryBreadcrumbs>
      }
    >
      <h1 className="text-2xl font-heading">{title}</h1>

      <ClosingForm path={`/repositories/${repository.id}`} acceptsDrafts={repository.accepts_drafts_once_closed} />
    </AppLayout>
  );
}
