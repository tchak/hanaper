import { Trans, useLingui } from '@lingui/react/macro';

import { AnswerSummary } from '../../components/application/AnswerSummary';
import type { SentAnswers } from '../../components/application/answers';
import { Breadcrumb, Breadcrumbs, RepositoriesBreadcrumb } from '../../components/Breadcrumbs';
import type { SchemaNode } from '../../components/schema/types';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';
import { useDates } from '../../useDates';

interface Props {
  repository: { id: string; name: string };
  organization: { name: string };
  application: {
    id: string;
    submitted_at: string;
    /** The email address of the owner who submitted the application. */
    submitted_by: string;
  };
  /** The form as it was when the application was submitted, with the answers it was submitted with. */
  form: {
    /** Its pages, without the nodes for the reviewers. */
    nodes: SchemaNode[];
    answers: SentAnswers;
  };
}

/** The application as its owners submitted it, for the reviewers: its answers or its form can have changed since. */
export default function ApplicationAsSubmitted({ repository, organization, application, form }: Props) {
  const { t } = useLingui();
  const email = application.submitted_by;
  const submittedAt = useDates({ dateStyle: 'long', timeStyle: 'short' }).format(new Date(application.submitted_at));

  return (
    <AppLayout
      title={t({
        comment:
          'Title of the page where a reviewer reads an application as it was first sent, before any change; {email} is the applicant',
        message: `Application from ${email}, as submitted`,
      })}
      breadcrumbs={
        <Breadcrumbs>
          <RepositoriesBreadcrumb />
          <Breadcrumb href={`/repositories/${repository.id}/applications`} isName>
            {repository.name}
          </Breadcrumb>
          <Breadcrumb href={`/repositories/${repository.id}/applications/${application.id}`} isName>
            {email}
          </Breadcrumb>
          <Breadcrumb>
            <Trans comment="Breadcrumb of the page where a reviewer reads an application as it was first sent, before any change">
              As submitted
            </Trans>
          </Breadcrumb>
        </Breadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <span className={muted}>
          {organization.name} › {repository.name}
        </span>
        <h1 className="text-2xl font-heading">
          <Trans comment="Heading of the page of an application a reviewer reads; {email} is the applicant's address">
            Application from {email}
          </Trans>
        </h1>
        <p className={`${muted} max-w-prose`}>
          <Trans>The application as it was submitted on {submittedAt}, before anything changed.</Trans>
        </p>
      </div>
      <AnswerSummary nodes={form.nodes} answers={form.answers} />
    </AppLayout>
  );
}
