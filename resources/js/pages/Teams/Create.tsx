import { Trans, useLingui } from '@lingui/react/macro';

import { Breadcrumb, TeamBreadcrumbs } from '../../components/Breadcrumbs';
import { DetailsForm } from '../../components/DetailsForm';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  organization: {
    id: string;
    name: string;
  };
}

export default function Create({ organization }: Props) {
  const { t } = useLingui();
  const { id, name } = organization;
  const title = t({ context: 'page title', comment: 'Title of the new team form page', message: 'Add team' });

  return (
    <AppLayout
      title={title}
      breadcrumbs={
        <TeamBreadcrumbs organization={organization}>
          <Breadcrumb>{title}</Breadcrumb>
        </TeamBreadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <h1 className="text-2xl font-heading">{title}</h1>
        <p className="text-sm text-fg-muted">
          <Trans comment="{name} is the organisation's name">
            The team will belong to {name}. You can add its members once it exists.
          </Trans>
        </p>
      </div>

      <DetailsForm
        action={`/organizations/${id}/teams`}
        method="post"
        submitLabel={
          <Trans context="button" comment="Button that submits the new team form">
            Add team
          </Trans>
        }
        cancelHref={`/organizations/${id}/teams`}
      />
    </AppLayout>
  );
}
