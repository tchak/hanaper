import { Trans, useLingui } from '@lingui/react/macro';

import { MergedChanges, type SentChanges } from '../../components/application/MergedChanges';
import { Breadcrumb, Breadcrumbs, RepositoriesBreadcrumb } from '../../components/Breadcrumbs';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  repository: { id: string; name: string };
  organization: { name: string };
  application: {
    id: string;
    /** The email address of the owner who submitted the application. */
    submitted_by: string;
  };
  changes: SentChanges;
}

/** What a correction or a review changed of an application, for its reviewers. */
export default function ApplicationChangeset({ repository, organization, application, changes }: Props) {
  const { t } = useLingui();
  const email = application.submitted_by;
  const applications = `/repositories/${repository.id}/applications`;

  return (
    <AppLayout
      title={t({
        comment:
          'Title of the page of what a correction changed of an application, for its reviewers; {email} is the applicant',
        message: `Changes to the application from ${email}`,
      })}
      breadcrumbs={
        <Breadcrumbs>
          <RepositoriesBreadcrumb />
          <Breadcrumb href={applications} isName>
            {repository.name}
          </Breadcrumb>
          <Breadcrumb href={`${applications}/${application.id}`} isName>
            {email}
          </Breadcrumb>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page of what a correction changed of an application">Changes</Trans>
          </Breadcrumb>
        </Breadcrumbs>
      }
    >
      <MergedChanges origin={`${organization.name} › ${repository.name}`} changes={changes} />
    </AppLayout>
  );
}
