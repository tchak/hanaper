import { Trans, useLingui } from '@lingui/react/macro';

import { AnswerSummary } from '../../components/application/AnswerSummary';
import type { SentAnswers } from '../../components/application/answers';
import { type ApplicationState, ApplicationStateBadge } from '../../components/ApplicationStateBadge';
import { Breadcrumb, Breadcrumbs, RepositoriesBreadcrumb } from '../../components/Breadcrumbs';
import { Card } from '../../components/Card';
import type { SchemaNode } from '../../components/schema/types';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  repository: { id: string; name: string };
  organization: { id: string; name: string };
  application: {
    id: string;
    state: ApplicationState;
    submitted_at: string;
    /** The email address of the owner who submitted the application. */
    submitted_by: string;
    /** The name of the team the application was submitted to, which the reviewer is a member of. */
    team: string;
  };
  /** The form the application answers now, and its answers. */
  form: {
    /** Its pages, without the nodes for the reviewers. */
    nodes: SchemaNode[];
    answers: SentAnswers;
  };
}

/** An application submitted to one of the reviewer's teams, with its answers as they are now. */
export default function Application({ repository, organization, application, form }: Props) {
  const { t, i18n } = useLingui();
  const dates = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long', timeStyle: 'short' });
  const email = application.submitted_by;

  return (
    <AppLayout
      title={t({
        comment:
          'Title of the page of an application a reviewer reads, as for a job or a grant; {email} is the applicant',
        message: `Application from ${email}`,
      })}
      breadcrumbs={
        <Breadcrumbs>
          <RepositoriesBreadcrumb />
          <Breadcrumb href={`/repositories/${repository.id}/applications`} isName>
            {repository.name}
          </Breadcrumb>
          <Breadcrumb isName>{email}</Breadcrumb>
        </Breadcrumbs>
      }
    >
      <div className="flex flex-col gap-2">
        <span className={muted}>
          {organization.name} › {repository.name}
        </span>
        <h1 className="flex items-center gap-3 text-2xl font-heading">
          <Trans comment="Heading of the page of an application a reviewer reads; {email} is the applicant's address">
            Application from {email}
          </Trans>
          <ApplicationStateBadge state={application.state} />
        </h1>
      </div>

      <Card>
        <dl className="grid grid-cols-[max-content_1fr] items-center gap-x-6 gap-y-3 text-sm">
          <dt className={muted}>
            <Trans comment="Label next to the identifier of an application">ID</Trans>
          </dt>
          <dd className="font-mono text-xs">{application.id}</dd>
          <dt className={muted}>
            <Trans comment="Label next to the date and time an application was submitted">Submitted at</Trans>
          </dt>
          <dd>{dates.format(new Date(application.submitted_at))}</dd>
          <dt className={muted}>
            <Trans comment="Label next to the name of the team an application was submitted to">Team</Trans>
          </dt>
          <dd>{application.team}</dd>
        </dl>
      </Card>

      <AnswerSummary nodes={form.nodes} answers={form.answers} />
    </AppLayout>
  );
}
