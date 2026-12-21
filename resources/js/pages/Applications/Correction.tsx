import { Trans, useLingui } from '@lingui/react/macro';

import type { SentCorrection } from '../../components/application/changes';
import { type CorrectedForm, CorrectionForm } from '../../components/application/CorrectionForm';
import { Breadcrumb, Breadcrumbs } from '../../components/Breadcrumbs';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  application: { id: string };
  /** The repository the application was submitted to. */
  repository: { name: string };
  organization: { name: string };
  form: CorrectedForm;
  correction: SentCorrection;
}

/** The corrections one of its owners makes to an application that is submitted, until they send or discard them. */
export default function Correction({ application, repository, organization, form, correction }: Props) {
  const { t } = useLingui();
  const { name } = repository;
  const path = `/applications/${application.id}`;

  return (
    <AppLayout
      title={t({
        comment: 'Title of the page where an applicant corrects the application they submitted',
        message: `Corrections to ${name}`,
      })}
      breadcrumbs={
        <Breadcrumbs>
          <Breadcrumb href="/applications">
            <Trans comment="Breadcrumb leading to the list of what the user has applied for, such as jobs or grants; not software">
              Applications
            </Trans>
          </Breadcrumb>
          <Breadcrumb href={path} isName>
            {name}
          </Breadcrumb>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page where an applicant corrects the application they submitted">
              Corrections
            </Trans>
          </Breadcrumb>
        </Breadcrumbs>
      }
    >
      <CorrectionForm
        origin={organization.name}
        heading={
          <Trans comment="Heading of the page where an applicant corrects the application they submitted; {name} is what they applied for">
            Corrections to {name}
          </Trans>
        }
        path={`${path}/correction`}
        answersPath={path}
        form={form}
        correction={correction}
      >
        <Trans>
          Your corrections are saved as you make them, but nobody else sees them until you send them. They are discarded
          if the review of your application starts first.
        </Trans>
      </CorrectionForm>
    </AppLayout>
  );
}
