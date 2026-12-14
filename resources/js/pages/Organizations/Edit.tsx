import { Trans, useLingui } from '@lingui/react/macro';

import { Breadcrumb, OrganizationBreadcrumbs } from '../../components/Breadcrumbs';
import { DetailsForm, SaveLabel } from '../../components/DetailsForm';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  organization: {
    id: string;
    name: string;
    description: string | null;
  };
}

export default function Edit({ organization }: Props) {
  const { t } = useLingui();
  const title = t({
    comment: 'Title of the page where an organisation is renamed and described',
    message: 'Edit organisation',
  });

  return (
    <AppLayout
      title={title}
      breadcrumbs={
        <OrganizationBreadcrumbs organization={organization}>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page where an organisation, a team or a repository is renamed and described">
              Edit
            </Trans>
          </Breadcrumb>
        </OrganizationBreadcrumbs>
      }
    >
      <h1 className="text-2xl font-heading">{title}</h1>

      <DetailsForm
        action={`/organizations/${organization.id}`}
        method="patch"
        defaults={organization}
        submitLabel={<SaveLabel />}
        cancelHref={`/organizations/${organization.id}`}
      />
    </AppLayout>
  );
}
