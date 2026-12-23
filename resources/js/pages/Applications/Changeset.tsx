import { Trans, useLingui } from '@lingui/react/macro';

import { MergedChanges, type SentChanges } from '../../components/application/MergedChanges';
import { Breadcrumb, Breadcrumbs } from '../../components/Breadcrumbs';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  application: { id: string };
  /** The repository the application was submitted to. */
  repository: { name: string };
  organization: { name: string };
  changes: SentChanges;
}

/** What a correction, by one of its owners or by a reviewer, changed of an application. */
export default function Changeset({ application, repository: { name }, organization, changes }: Props) {
  const { t } = useLingui();

  return (
    <AppLayout
      title={t({
        comment:
          'Title of the page of what a correction changed of an application, for the applicant; {name} is what they applied for',
        message: `Changes to ${name}`,
      })}
      breadcrumbs={
        <Breadcrumbs>
          <Breadcrumb href="/applications">
            <Trans comment="Breadcrumb leading to the list of what the user has applied for, such as jobs or grants; not software">
              Applications
            </Trans>
          </Breadcrumb>
          <Breadcrumb href={`/applications/${application.id}`} isName>
            {name}
          </Breadcrumb>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page of what a correction changed of an application">Changes</Trans>
          </Breadcrumb>
        </Breadcrumbs>
      }
    >
      <MergedChanges origin={`${organization.name} › ${name}`} changes={changes} />
    </AppLayout>
  );
}
