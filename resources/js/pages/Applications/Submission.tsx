import { Trans } from '@lingui/react/macro';
import { CircleCheck } from 'lucide-react';

import type { ApplicationState } from '../../components/ApplicationStateBadge';
import { Breadcrumb, Breadcrumbs } from '../../components/Breadcrumbs';
import { Card } from '../../components/Card';
import { Link } from '../../components/Link';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  application: { id: string; state: ApplicationState };
  /** The repository the application was submitted to. */
  repository: { name: string };
  organization: { name: string };
}

/** What a submission that goes through lands on: thanks for the application, which it links back to. */
export default function Submission({ application, repository, organization }: Props) {
  const { name } = repository;
  const page = `/applications/${application.id}`;

  return (
    <AppLayout
      breadcrumbs={
        <Breadcrumbs>
          <Breadcrumb href="/applications">
            <Trans comment="Breadcrumb leading to the list of what the user has applied for, such as jobs or grants; not software">
              Applications
            </Trans>
          </Breadcrumb>
          <Breadcrumb href={page} isName>
            {name}
          </Breadcrumb>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page that confirms an application was sent">Submission</Trans>
          </Breadcrumb>
        </Breadcrumbs>
      }
    >
      <Card className="flex flex-col items-start gap-4">
        <CircleCheck aria-hidden className="size-8 text-success-soft-fg" />
        <span className={muted}>{organization.name}</span>
        <h1 className="text-2xl font-heading">
          <Trans comment="Title of the page shown once an application, as for a job or a grant, has been sent">
            Thank you for your application
          </Trans>
        </h1>
        <p className="max-w-prose">
          {application.state === 'approved' ? (
            <Trans comment="{name} is the name of the repository the application was sent to">
              Your application to {name} has been submitted and approved.
            </Trans>
          ) : (
            <Trans comment="{name} is the name of the repository the application was sent to">
              Your application to {name} has been submitted. The team you submitted it to will review it.
            </Trans>
          )}
        </p>
        <Link href={page}>
          <Trans comment="Link from the page that confirms an application was sent back to the application">
            Go to your application
          </Trans>
        </Link>
      </Card>
    </AppLayout>
  );
}
