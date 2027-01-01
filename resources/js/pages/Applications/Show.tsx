import { usePage } from '@inertiajs/react';
import { Trans } from '@lingui/react/macro';

import { AnswerSummary } from '../../components/application/AnswerSummary';
import { ApplicationDecision, type Decision } from '../../components/application/ApplicationDecision';
import { ApplicationHistory, type HistoryEntry } from '../../components/application/ApplicationHistory';
import { ApplicationForm } from '../../components/application/ApplicationForm';
import type { SentAnswers } from '../../components/application/answers';
import { CorrectionButton } from '../../components/application/CorrectionButton';
import { REVIEW, urlOf } from '../../components/application/pages';
import { type ApplicationState, ApplicationStateBadge } from '../../components/ApplicationStateBadge';
import { Breadcrumb, Breadcrumbs } from '../../components/Breadcrumbs';
import { Card } from '../../components/Card';
import { Link } from '../../components/Link';
import type { ChoiceOption, SchemaNode } from '../../components/schema/types';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';
import { toTheMinute, useDates } from '../../useDates';

interface Props {
  title: string;
  application: {
    id: string;
    /** What people name it by. */
    short_id: string;
    state: ApplicationState;
    created_at: string;
    /** Null until the application is submitted. */
    submitted_at: string | null;
    /** Until when a draft is kept if nobody changes it. Null once it is submitted. */
    expires_at: string | null;
    /** The name of the team the application was submitted to, which reviews it. */
    team: string | null;
  };
  /** The repository the application was made to. */
  repository: {
    name: string;
    description: string | null;
    /** False once the repository is closed. */
    accepts_applications: boolean;
    /** Whether a draft can be submitted: a closed repository may still take those it has. */
    accepts_submissions: boolean;
    /** Until when a draft can be submitted, when the repository is to close and won't take any after that. */
    submission_deadline: string | null;
    /** Whether the repository has a default team, which a draft is submitted to. */
    has_default_team: boolean;
    /** Whether an application can still be corrected once it is submitted, until its review starts. */
    allows_corrections: boolean;
  };
  organization: {
    name: string;
  };
  /** Whether the user confirmed their email address, which a draft is only submitted with. */
  has_confirmed_email: boolean;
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
  /** The keys of the answers that were changed since the application was submitted. */
  changed: string[];
  /** How the review of the application ended, and why, once it did. */
  decision: Decision | null;
  /** Each change of the application's state and each correction sent, the first first. */
  history: HistoryEntry[];
  /** Whether the user has corrections they haven't sent, which nobody else sees. */
  has_correction: boolean;
  can: {
    submit: boolean;
    /** Whether the user can change the answers: an owner can, until the application is submitted. */
    write: boolean;
    /** Whether an owner can correct the application: once it is submitted, until its review starts. */
    correct: boolean;
    /** Whether the user can start another application from this one: once its repository is closed, nobody can. */
    duplicate: boolean;
  };
}

export default function Show({
  title,
  application,
  repository,
  organization,
  has_confirmed_email: hasConfirmedEmail,
  form,
  changed,
  decision,
  history,
  has_correction: hasCorrection,
  can,
}: Props) {
  const { url } = usePage();
  const { name } = repository;
  const path = `/applications/${application.id}`;
  const dates = useDates({ dateStyle: 'long' });
  const startedOn = dates.format(new Date(application.created_at));
  const expiresOn = application.expires_at && dates.format(new Date(application.expires_at));
  const moments = useDates(toTheMinute);
  const deadline = repository.submission_deadline && moments.format(new Date(repository.submission_deadline));
  const submittedOn = application.submitted_at && dates.format(new Date(application.submitted_at));

  return (
    <AppLayout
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
            <h1 className="text-2xl font-heading">{title}</h1>
            {repository.description && (
              <p className={`${muted} max-w-prose whitespace-pre-line`}>{repository.description}</p>
            )}
          </div>
          <div className="flex shrink-0 gap-2">
            <Link variant="secondary" href={`${path}/owners`}>
              <Trans comment="Link at the top of an application's page to the people who own it with the user, and those invited to">
                Owners
              </Trans>
            </Link>
            {application.submitted_at && (
              <Link variant="secondary" href={`${path}/pdf`} download>
                <Trans comment="Link at the top of a submitted application's page to a PDF of it, which the browser saves">
                  Download PDF
                </Trans>
              </Link>
            )}
            {can.duplicate && (
              <Link variant="secondary" href={`${path}/duplicate/create`}>
                <Trans comment="Link at the top of an application's page to where another is started from it; a verb">
                  Duplicate
                </Trans>
              </Link>
            )}
            {can.correct && <CorrectionButton path={`${path}/correction`} hasCorrection={hasCorrection} />}
            {can.write && (
              <Link variant="secondary" href={urlOf(url, REVIEW)}>
                <Trans comment="Link at the top of a draft application's page to the step from which it is sent, after its pages">
                  Review and submit
                </Trans>
              </Link>
            )}
          </div>
        </div>

        {can.correct && hasCorrection && (
          <p
            role="note"
            className="rounded-box border border-info-line bg-info-soft px-4 py-3 text-sm text-info-soft-fg"
          >
            <Trans>
              You have corrections that you haven't sent. What is below is your application without them, as the
              reviewers see it.
            </Trans>
          </p>
        )}

        {can.write && !repository.accepts_applications && repository.accepts_submissions && (
          <p
            role="note"
            className="rounded-box border border-info-line bg-info-soft px-4 py-3 text-sm text-info-soft-fg"
          >
            <Trans>This repository is closed to new applications, but this one can still be submitted.</Trans>
          </p>
        )}

        {decision && <ApplicationDecision decision={decision} />}

        <Card>
          <dl className="grid grid-cols-[max-content_1fr] items-center gap-x-6 gap-y-3 text-sm">
            <dt className={muted}>
              <Trans comment="Label next to the identifier of an application">ID</Trans>
            </dt>
            <dd className="font-mono select-all">{application.short_id}</dd>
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
            {deadline && (
              <>
                <dt className={muted}>
                  <Trans comment="Label next to the day and the time from which a draft application can't be submitted any more">
                    Submit before
                  </Trans>
                </dt>
                <dd>{deadline}</dd>
              </>
            )}
            {expiresOn && (
              <>
                <dt className={muted}>
                  <Trans comment="Label next to the day a draft application is deleted, unless it is changed or submitted before">
                    Kept until
                  </Trans>
                </dt>
                <dd>
                  {hasConfirmedEmail ? (
                    <Trans comment="Next to 'Kept until' on a draft application; {expiresOn} is a day">
                      {expiresOn}, or longer if you go on changing it
                    </Trans>
                  ) : (
                    <Trans comment="Next to 'Kept until' on a draft application; {expiresOn} is a day">
                      {expiresOn}, or longer if you confirm your email address
                    </Trans>
                  )}
                </dd>
              </>
            )}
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

        {history.length > 0 && <ApplicationHistory entries={history} path={path} />}

        {can.write ? (
          <ApplicationForm
            path={path}
            action={`${path}/submission`}
            nodes={form.nodes}
            answers={form.answers}
            listed={form.listed}
            fewOptions={form.few_options}
            maxRows={form.max_rows}
            submission={{
              hasDefaultTeam: repository.has_default_team,
              acceptsSubmissions: repository.accepts_submissions,
              hasConfirmedEmail,
              allowsCorrections: repository.allows_corrections,
            }}
          />
        ) : (
          <AnswerSummary nodes={form.nodes} answers={form.answers} history={{ path, changed }} />
        )}
      </div>
    </AppLayout>
  );
}
