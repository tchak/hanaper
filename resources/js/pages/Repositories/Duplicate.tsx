import { Trans } from '@lingui/react/macro';

import { Breadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { DuplicateForm } from '../../components/DuplicateForm';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  title: string;
  repository: {
    id: string;
    name: string;
    description: string | null;
  };
  organization: {
    id: string;
    name: string;
  };
  /** What the duplicate is called, unless the user writes something else. */
  suggested_name: string;
  /** Whether the form has changes that aren't published. */
  has_unpublished_changes: boolean;
  /** Whether conditions send applications to the teams of the repository. */
  has_routing_rules: boolean;
  closing_time_has_passed: boolean;
}

export default function Duplicate({
  title,
  repository,
  organization,
  suggested_name,
  has_unpublished_changes,
  has_routing_rules,
  closing_time_has_passed,
}: Props) {
  return (
    <AppLayout
      breadcrumbs={
        <RepositoryBreadcrumbs organization={organization} repository={repository}>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page where a repository is duplicated; a verb">Duplicate</Trans>
          </Breadcrumb>
        </RepositoryBreadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">{title}</h1>
        <p className={`${muted} max-w-prose`}>
          <Trans comment="{0} is the organisation's name">
            The copy will be a draft that belongs to {organization.name}. The applications are never copied.
          </Trans>
        </p>
      </div>

      <DuplicateForm
        path={`/repositories/${repository.id}`}
        organizationId={organization.id}
        defaults={{ name: suggested_name, description: repository.description }}
        hasUnpublishedChanges={has_unpublished_changes}
        hasRoutingRules={has_routing_rules}
        closingTimeHasPassed={closing_time_has_passed}
      />
    </AppLayout>
  );
}
