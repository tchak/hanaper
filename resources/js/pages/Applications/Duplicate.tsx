import { Trans } from '@lingui/react/macro';

import { DuplicateApplicationForm } from '../../components/application/DuplicateApplicationForm';
import { Breadcrumb, Breadcrumbs } from '../../components/Breadcrumbs';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  title: string;
  application: { id: string };
  /** The repository both applications are made to. */
  repository: { name: string };
  organization: { name: string };
  /** The other owners of the application, who can be kept. */
  owners: { id: string; email: string }[];
  /** Whether the form was changed since the one the application answers. */
  has_other_form: boolean;
}

export default function Duplicate({ title, application, repository, organization, owners, has_other_form }: Props) {
  const path = `/applications/${application.id}`;

  return (
    <AppLayout
      breadcrumbs={
        <Breadcrumbs>
          <Breadcrumb href="/applications">
            <Trans comment="Breadcrumb leading to the list of what the user has applied for, such as jobs or grants; not software">
              Applications
            </Trans>
          </Breadcrumb>
          <Breadcrumb href={path} isName>
            {repository.name}
          </Breadcrumb>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page where an application is duplicated; a verb">Duplicate</Trans>
          </Breadcrumb>
        </Breadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <span className={muted}>{organization.name}</span>
        <h1 className="text-2xl font-heading">{title}</h1>
        <p className={`${muted} max-w-prose`}>
          <Trans>Your new application will be a draft. This one stays as it is.</Trans>
        </p>
      </div>

      <DuplicateApplicationForm path={path} owners={owners} hasOtherForm={has_other_form} />
    </AppLayout>
  );
}
