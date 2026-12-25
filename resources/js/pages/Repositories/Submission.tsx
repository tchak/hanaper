import { Trans } from '@lingui/react/macro';

import { Breadcrumb, RepositoryBreadcrumbs } from '../../components/Breadcrumbs';
import { type OnSubmission, SubmissionForm } from '../../components/SubmissionForm';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  title: string;
  repository: {
    id: string;
    name: string;
    on_submission: OnSubmission;
    /** Whether the form can have the reviewers answer a field before an application is approved. */
    requires_review: boolean;
  };
  organization: {
    id: string;
    name: string;
  };
}

export default function Submission({ title, repository, organization }: Props) {
  return (
    <AppLayout
      breadcrumbs={
        <RepositoryBreadcrumbs organization={organization} repository={repository}>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page where what becomes of the applications sent to a repository is set; a noun">
              Submission
            </Trans>
          </Breadcrumb>
        </RepositoryBreadcrumbs>
      }
    >
      <h1 className="text-2xl font-heading">{title}</h1>

      <SubmissionForm
        path={`/repositories/${repository.id}`}
        onSubmission={repository.on_submission}
        requiresReview={repository.requires_review}
      />
    </AppLayout>
  );
}
