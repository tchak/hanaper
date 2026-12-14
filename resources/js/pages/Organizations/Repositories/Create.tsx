import { Trans, useLingui } from '@lingui/react/macro';
import { useState } from 'react';

import { Breadcrumb, OrganizationBreadcrumbs } from '../../../components/Breadcrumbs';
import { DetailsForm } from '../../../components/DetailsForm';
import { PathField, useSuggestedPath } from '../../../components/PathField';
import { AppLayout } from '../../../layouts/AppLayout';

interface Props {
  organization: {
    id: string;
    name: string;
  };
}

export default function Create({ organization }: Props) {
  const { t } = useLingui();
  const { id, name } = organization;
  const [repositoryName, setRepositoryName] = useState('');
  const [path, setPath] = useSuggestedPath(id, repositoryName);
  const title = t({
    context: 'page title',
    comment: 'Title of the new repository form page',
    message: 'Add repository',
  });

  return (
    <AppLayout
      title={title}
      breadcrumbs={
        <OrganizationBreadcrumbs organization={organization}>
          <Breadcrumb>{title}</Breadcrumb>
        </OrganizationBreadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">{title}</h1>
        <p className="text-sm text-fg-muted">
          <Trans comment="{name} is the organisation's name">
            The repository will belong to {name}. You can assign teams to it once it exists.
          </Trans>
        </p>
      </div>

      <DetailsForm
        action={`/organizations/${id}/repositories`}
        method="post"
        submitLabel={
          <Trans context="button" comment="Button that submits the new repository form">
            Add repository
          </Trans>
        }
        cancelHref={`/organizations/${id}`}
        onNameChange={setRepositoryName}
      >
        <PathField organizationId={id} value={path} onChange={setPath} />
      </DetailsForm>
    </AppLayout>
  );
}
