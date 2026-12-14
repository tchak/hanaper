import { Trans, useLingui } from '@lingui/react/macro';

import { Breadcrumb, Breadcrumbs, OrganizationsBreadcrumb } from '../../components/Breadcrumbs';
import { DetailsForm } from '../../components/DetailsForm';
import { AppLayout } from '../../layouts/AppLayout';

export default function Create() {
  const { t } = useLingui();
  const title = t({
    context: 'page title',
    comment: 'Title of the new organisation form page',
    message: 'Add organisation',
  });

  return (
    <AppLayout
      title={title}
      breadcrumbs={
        <Breadcrumbs>
          <OrganizationsBreadcrumb />
          <Breadcrumb>{title}</Breadcrumb>
        </Breadcrumbs>
      }
    >
      <h1 className="text-2xl font-heading">{title}</h1>

      <DetailsForm
        action="/organizations"
        method="post"
        submitLabel={
          <Trans context="button" comment="Button that submits the new organisation form">
            Add organisation
          </Trans>
        }
        cancelHref="/organizations"
      />
    </AppLayout>
  );
}
