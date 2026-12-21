import { Trans, useLingui } from '@lingui/react/macro';

import { ApplicationForm } from '../../components/application/ApplicationForm';
import type { SentAnswers } from '../../components/application/answers';
import type { SentCorrection } from '../../components/application/changes';
import { Breadcrumb, Breadcrumbs } from '../../components/Breadcrumbs';
import { Button } from '../../components/Button';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import type { ChoiceOption, SchemaNode } from '../../components/schema/types';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  application: { id: string };
  /** The repository the application was submitted to. */
  repository: { name: string };
  organization: { name: string };
  /** The form as `Applications/Show` has it, with the answers as they are corrected. */
  form: {
    nodes: SchemaNode[];
    answers: SentAnswers;
    listed: Record<string, ChoiceOption[]>;
    few_options: number;
    max_rows: number;
  };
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
      <div className="flex max-w-3xl flex-col gap-6">
        <div className="flex items-start justify-between gap-4">
          <div className="flex flex-col gap-2">
            <span className={muted}>{organization.name}</span>
            <h1 className="text-2xl font-heading">
              <Trans comment="Heading of the page where an applicant corrects the application they submitted; {name} is what they applied for">
                Corrections to {name}
              </Trans>
            </h1>
            <p className={`${muted} max-w-prose`}>
              <Trans>
                Your corrections are saved as you make them, but nobody else sees them until you send them. They are
                discarded if the review of your application starts first.
              </Trans>
            </p>
          </div>
          <ConfirmDialog
            trigger={
              <Button variant="secondary">
                <Trans comment="Button that gives up the corrections an applicant hasn't sent">Discard</Trans>
              </Button>
            }
            title={t`Discard your corrections?`}
            confirmLabel={t({
              comment: 'Button that confirms the corrections to an application are given up',
              message: 'Discard',
            })}
            action={`${path}/correction`}
            method="delete"
          >
            <Trans>What you changed will be lost, and your application will stay as it is.</Trans>
          </ConfirmDialog>
        </div>

        <ApplicationForm
          application={application.id}
          nodes={form.nodes}
          answers={form.answers}
          listed={form.listed}
          fewOptions={form.few_options}
          maxRows={form.max_rows}
          correction={correction}
        />
      </div>
    </AppLayout>
  );
}
