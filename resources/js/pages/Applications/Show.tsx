import { usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';

import { AnswerSummary } from '../../components/application/AnswerSummary';
import { ApplicationDecision, type Decision } from '../../components/application/ApplicationDecision';
import { ApplicationHistory, type Transition } from '../../components/application/ApplicationHistory';
import { ApplicationForm } from '../../components/application/ApplicationForm';
import type { SentAnswers } from '../../components/application/answers';
import { REVIEW, urlOf } from '../../components/application/pages';
import { type ApplicationState, ApplicationStateBadge } from '../../components/ApplicationStateBadge';
import { Breadcrumb, Breadcrumbs } from '../../components/Breadcrumbs';
import { Card } from '../../components/Card';
import { Link } from '../../components/Link';
import type { ChoiceOption, SchemaNode } from '../../components/schema/types';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  application: {
    id: string;
    state: ApplicationState;
    created_at: string;
    /** Null until the application is submitted. */
    submitted_at: string | null;
    /** The name of the team the application was submitted to, which reviews it. */
    team: string | null;
    /** Whether the application as it was submitted can differ from what is shown, which it then has a page of. */
    can_differ_from_submitted: boolean;
  };
  /** The repository the application was made to. */
  repository: {
    name: string;
    description: string | null;
    /** False once the repository is closed, which keeps a draft from being submitted. */
    accepts_applications: boolean;
    /** Whether the repository has a default team, which a draft is submitted to. */
    has_default_team: boolean;
  };
  organization: {
    name: string;
  };
  /** The form the application answers, as the revision it was started on has it. */
  form: {
    /** Its pages, without the nodes for the reviewers. */
    nodes: SchemaNode[];
    answers: SentAnswers;
    /** All the options of the choices that leave few enough of them to an option set to be shown whole, by choice. */
    listed: Record<string, ChoiceOption[]>;
    /** How many options a choice has at most to be shown whole, each with a radio or a checkbox. */
    few_options: number;
    /** How many entries a repetition holds at most. */
    max_rows: number;
  };
  /** How the review of the application ended, and why, once it did. */
  decision: Decision | null;
  /** Each change of the application's state, the first first, with why the reviewers made it. */
  history: Transition[];
  can: {
    submit: boolean;
    /** Whether the user can change the answers: an owner can, until the application is submitted. */
    write: boolean;
  };
}

export default function Show({ application, repository, organization, form, decision, history, can }: Props) {
  const { i18n } = useLingui();
  const { url } = usePage();
  const { name } = repository;
  const dates = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long' });
  const startedOn = dates.format(new Date(application.created_at));
  const submittedOn = application.submitted_at && dates.format(new Date(application.submitted_at));

  return (
    <AppLayout
      title={name}
      breadcrumbs={
        <Breadcrumbs>
          <Breadcrumb href="/applications">
            <Trans comment="Breadcrumb leading to the list of what the user has applied for, such as jobs or grants; not software">
              Applications
            </Trans>
          </Breadcrumb>
          <Breadcrumb isName>{name}</Breadcrumb>
        </Breadcrumbs>
      }
    >
      {/* A form reads down a column: its fields don't stretch across a wide screen. */}
      <div className="flex max-w-3xl flex-col gap-6">
        <div className="flex items-start justify-between gap-4">
          <div className="flex flex-col gap-2">
            <span className={muted}>{organization.name}</span>
            <h1 className="text-2xl font-heading">{name}</h1>
            {repository.description && (
              <p className={`${muted} max-w-prose whitespace-pre-line`}>{repository.description}</p>
            )}
          </div>
          <div className="flex shrink-0 gap-2">
            <Link variant="secondary" href={`/applications/${application.id}/owners`}>
              <Trans comment="Link at the top of an application's page to the people who own it with the user, and those invited to">
                Owners
              </Trans>
            </Link>
            {application.submitted_at && (
              <Link variant="secondary" href={`/applications/${application.id}/pdf`} download>
                <Trans comment="Link at the top of a submitted application's page to a PDF of it, which the browser saves">
                  Download PDF
                </Trans>
              </Link>
            )}
            {can.write && (
              <Link variant="secondary" href={urlOf(url, REVIEW)}>
                <Trans comment="Link at the top of a draft application's page to the step from which it is sent, after its pages">
                  Review and submit
                </Trans>
              </Link>
            )}
          </div>
        </div>

        {decision && <ApplicationDecision decision={decision} />}

        <Card>
          <dl className="grid grid-cols-[max-content_1fr] items-center gap-x-6 gap-y-3 text-sm">
            <dt className={muted}>
              <Trans comment="Label next to the state of an application, such as Draft or Submitted">State</Trans>
            </dt>
            <dd>
              <ApplicationStateBadge state={application.state} />
            </dd>
            <dt className={muted}>
              <Trans comment="Label next to the day the user started an application">Started on</Trans>
            </dt>
            <dd>{startedOn}</dd>
            {submittedOn && (
              <>
                <dt className={muted}>
                  <Trans comment="Label next to the day an application was submitted">Submitted on</Trans>
                </dt>
                <dd>{submittedOn}</dd>
              </>
            )}
            {application.team && (
              <>
                <dt className={muted}>
                  <Trans comment="Label next to the name of the team an application was submitted to">Team</Trans>
                </dt>
                <dd>{application.team}</dd>
              </>
            )}
          </dl>
        </Card>

        {history.length > 0 && <ApplicationHistory transitions={history} />}

        {can.write ? (
          <ApplicationForm
            application={application.id}
            nodes={form.nodes}
            answers={form.answers}
            listed={form.listed}
            fewOptions={form.few_options}
            maxRows={form.max_rows}
            submission={{
              hasDefaultTeam: repository.has_default_team,
              acceptsApplications: repository.accepts_applications,
            }}
          />
        ) : (
          <>
            {application.can_differ_from_submitted && (
              <p className={muted}>
                <Trans>
                  The form has changed since this application was submitted.{' '}
                  <Link href={`/applications/${application.id}/as-submitted`}>See it as it was submitted</Link>.
                </Trans>
              </p>
            )}
            <AnswerSummary nodes={form.nodes} answers={form.answers} />
          </>
        )}
      </div>
    </AppLayout>
  );
}
