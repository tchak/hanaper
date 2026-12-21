import { Trans, useLingui } from '@lingui/react/macro';

import type { SentCorrection } from '../../components/application/changes';
import { type CorrectedForm, CorrectionForm } from '../../components/application/CorrectionForm';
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
  form: CorrectedForm;
  correction: SentCorrection;
}

/** The corrections a reviewer makes to an application as its owners would, until they send or discard them. */
export default function ApplicationCorrection({ repository, organization, application, form, correction }: Props) {
  const { t } = useLingui();
  const email = application.submitted_by;
  const applications = `/repositories/${repository.id}/applications`;
  const path = `${applications}/${application.id}/correction`;

  return (
    <AppLayout
      title={t({
        comment: 'Title of the page where a reviewer corrects the application they review; {email} is the applicant',
        message: `Corrections to the application from ${email}`,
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
            <Trans comment="Breadcrumb of the page where a reviewer corrects the application they review">
              Corrections
            </Trans>
          </Breadcrumb>
        </Breadcrumbs>
      }
    >
      <CorrectionForm
        origin={`${organization.name} › ${repository.name}`}
        heading={
          <Trans comment="Heading of the page where a reviewer corrects the application they review; {email} is the applicant's address">
            Corrections to the application from {email}
          </Trans>
        }
        path={path}
        answersPath={path}
        form={form}
        correction={correction}
      >
        <Trans>
          Your corrections are saved as you make them, but nobody else sees them until you send them. The applicant will
          then see that a reviewer corrected their answers, but not who. They are discarded if the review of the
          application starts first.
        </Trans>
      </CorrectionForm>
    </AppLayout>
  );
}
