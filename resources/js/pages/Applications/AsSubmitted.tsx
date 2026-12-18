import { Trans, useLingui } from '@lingui/react/macro';

import { AnswerSummary } from '../../components/application/AnswerSummary';
import type { SentAnswers } from '../../components/application/answers';
import { Breadcrumb, Breadcrumbs } from '../../components/Breadcrumbs';
import type { SchemaNode } from '../../components/schema/types';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  application: { id: string; submitted_at: string };
  repository: { name: string };
  organization: { name: string };
  /** The form as it was when the application was submitted, with the answers it was submitted with. */
  form: {
    /** Its pages, without the nodes for the reviewers. */
    nodes: SchemaNode[];
    answers: SentAnswers;
  };
}

/** The application as it was submitted, which can differ from what it shows now that the form has changed. */
export default function AsSubmitted({ application, repository, organization, form }: Props) {
  const { t, i18n } = useLingui();
  const { name } = repository;
  const submittedOn = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long' }).format(
    new Date(application.submitted_at),
  );

  return (
    <AppLayout
      title={t({
        comment: 'Title of the page of an application as it was sent, before the form changed',
        message: `${name}, as submitted`,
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
            <Trans comment="Breadcrumb of the page of an application as it was sent, before the form changed">
              As submitted
            </Trans>
          </Breadcrumb>
        </Breadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <span className={muted}>{organization.name}</span>
        <h1 className="text-2xl font-heading">{name}</h1>
        <p className={`${muted} max-w-prose`}>
          <Trans>The application as it was submitted on {submittedOn}, before the form changed.</Trans>
        </p>
      </div>
      <AnswerSummary nodes={form.nodes} answers={form.answers} />
    </AppLayout>
  );
}
