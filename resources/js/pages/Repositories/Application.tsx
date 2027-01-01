import { usePage } from '@inertiajs/react';
import { Trans } from '@lingui/react/macro';
import { useMemo } from 'react';

import { ApplicationLabelsMenu } from '../../components/ApplicationLabelsMenu';
import { AnswerSummary } from '../../components/application/AnswerSummary';
import { ApplicationHistory, type HistoryEntry } from '../../components/application/ApplicationHistory';
import { answersOf, type SentAnswers } from '../../components/application/answers';
import { AssessmentButton, AssessmentForm, type SentAssessment } from '../../components/application/AssessmentForm';
import { CorrectionButton } from '../../components/application/CorrectionButton';
import { lacksForDecision, pageIn, visiblePages } from '../../components/application/pages';
import { type Handover, MoveToTeam, RestoreAutomaticRouting } from '../../components/application/HandoverActions';
import { ReviewActions, type ReviewMoves } from '../../components/application/ReviewActions';
import { hiddenBy } from '../../components/application/visibility';
import { type ApplicationState, ApplicationStateBadge } from '../../components/ApplicationStateBadge';
import { Breadcrumb, Breadcrumbs, RepositoriesBreadcrumb } from '../../components/Breadcrumbs';
import { Card } from '../../components/Card';
import { type Label, LabelList } from '../../components/LabelBadge';
import { Link } from '../../components/Link';
import type { SchemaNode } from '../../components/schema/types';
import { muted } from '../../components/styles';
import { AppLayout } from '../../layouts/AppLayout';
import { useDates } from '../../useDates';

interface Props {
  title: string;
  repository: { id: string; name: string };
  organization: { id: string; name: string };
  application: {
    id: string;
    /** What people name it by. */
    short_id: string;
    state: ApplicationState;
    submitted_at: string;
    /** The email address of the owner who submitted the application. */
    submitted_by: string;
    /** The name of the team the application is with, which the reviewer is a member of. */
    team: string;
    /** What reviewers marked the application with, in the order they put the labels on it. */
    labels: Label[];
    /** Whether its answers or its form can have changed since it was submitted. */
    changed_since_submitted: boolean;
  };
  /** Where the reviewer can move the application, and what tells its team. */
  handover: Handover;
  /** The labels of the repository, which the application can be marked with. */
  labels: Label[];
  /** The form the application answers now, and its answers. */
  form: {
    /** Its pages, with the nodes for the reviewers only. */
    nodes: SchemaNode[];
    answers: SentAnswers;
  };
  /** The keys of the answers that were changed since the application was submitted. */
  changed: string[];
  /** Each change of the application's state, each correction sent and each review submitted, the first first. */
  history: HistoryEntry[];
  /** What the reviewer has open of the fields for the reviewers only, while they fill them in. */
  assessment: SentAssessment | null;
  /** Whether they have some, which nobody else sees until they submit it. */
  has_assessment: boolean;
  /** Whether the reviewer has corrections they haven't sent, which nobody else sees. */
  has_correction: boolean;
  can: ReviewMoves & {
    /** Whether the answers can be corrected: until the review of the application starts. */
    correct: boolean;
  };
}

/** An application submitted to one of the reviewer's teams, with its answers as they are now. */
export default function Application({
  title,
  repository,
  organization,
  application,
  handover,
  labels,
  form,
  changed,
  history,
  assessment,
  has_assessment: hasAssessment,
  has_correction: hasCorrection,
  can,
}: Props) {
  const { url } = usePage();
  const dates = useDates({ dateStyle: 'long', timeStyle: 'short' });
  const email = application.submitted_by;
  const path = `/repositories/${repository.id}/applications/${application.id}`;
  const { hidden, lacks } = useMemo(() => {
    const answers = answersOf(form.answers);
    const hidden = hiddenBy(form.nodes, answers);

    return { hidden, lacks: lacksForDecision(form.nodes, answers, hidden) };
  }, [form]);

  return (
    <AppLayout
      breadcrumbs={
        <Breadcrumbs>
          <RepositoriesBreadcrumb />
          <Breadcrumb href={`/repositories/${repository.id}/applications`} isName>
            {repository.name}
          </Breadcrumb>
          {assessment ? (
            <Breadcrumb href={path} isName>
              {email}
            </Breadcrumb>
          ) : (
            <Breadcrumb isName>{email}</Breadcrumb>
          )}
          {assessment && (
            <Breadcrumb>
              <Trans comment="Breadcrumb of the page where a reviewer fills in the fields that only the reviewers see">
                Reviewers only
              </Trans>
            </Breadcrumb>
          )}
        </Breadcrumbs>
      }
    >
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-2">
          <span className={muted}>
            {organization.name} › {repository.name}
          </span>
          <h1 className="flex items-center gap-3 text-2xl font-heading">
            {title}
            <ApplicationStateBadge state={application.state} />
          </h1>
        </div>
        <div className="flex flex-wrap items-center justify-end gap-2">
          {!assessment && (
            <ReviewActions
              path={path}
              email={email}
              can={can}
              hasCorrection={hasCorrection}
              decision={{ ...lacks, hasAssessment }}
            />
          )}
          {!assessment && can.correct && (
            <CorrectionButton path={`${path}/correction`} hasCorrection={hasCorrection} variant="secondary" />
          )}
          {!assessment && handover.teams.length > 0 && <MoveToTeam path={path} teams={handover.teams} />}
          {!assessment && handover.automatic_team !== null && (
            <RestoreAutomaticRouting path={path} team={application.team} automaticTeam={handover.automatic_team} />
          )}
          <ApplicationLabelsMenu action={`${path}/labels`} labels={labels} chosen={application.labels} />
          <Link variant="secondary" href={`${path}/pdf`} download>
            <Trans comment="Link at the top of the page of an application a reviewer reads to a PDF of it, which the browser saves">
              Download PDF
            </Trans>
          </Link>
        </div>
      </div>

      {!assessment && hasAssessment && (
        <p role="note" className="rounded-box border border-info-line bg-info-soft px-4 py-3 text-sm text-info-soft-fg">
          <Trans>
            You have answers in the fields for reviewers only that you haven't submitted. What is below is the
            application without them, as the other reviewers see it.
          </Trans>
        </p>
      )}

      {!assessment && can.correct && hasCorrection && (
        <p role="note" className="rounded-box border border-info-line bg-info-soft px-4 py-3 text-sm text-info-soft-fg">
          <Trans>
            You have corrections that you haven't sent. What is below is the application without them, as everyone else
            sees it.
          </Trans>
        </p>
      )}

      <Card>
        <dl className="grid grid-cols-[max-content_1fr] items-center gap-x-6 gap-y-3 text-sm">
          <dt className={muted}>
            <Trans comment="Label next to the identifier of an application">ID</Trans>
          </dt>
          <dd className="font-mono select-all">{application.short_id}</dd>
          <dt className={muted}>
            <Trans comment="Label next to the date and time an application was submitted">Submitted at</Trans>
          </dt>
          <dd>{dates.format(new Date(application.submitted_at))}</dd>
          <dt className={muted}>
            <Trans comment="Label next to the name of the team an application is with">Team</Trans>
          </dt>
          <dd>
            {application.team}
            {handover.is_manual && (
              <span className={muted}>
                {' '}
                <Trans comment="After the name of the team an application is with: a reviewer moved it there, so its answers no longer tell its team">
                  (moved there by a reviewer)
                </Trans>
              </span>
            )}
          </dd>
          <dt className={muted}>
            <Trans comment="Label next to the labels reviewers marked an application with">Labels</Trans>
          </dt>
          <dd>
            {application.labels.length > 0 ? (
              <LabelList labels={application.labels} />
            ) : (
              <span className={muted}>
                <Trans comment="In place of the labels of an application that has none">None</Trans>
              </span>
            )}
          </dd>
        </dl>
      </Card>

      <ApplicationHistory entries={history} path={path} />

      {application.changed_since_submitted && (
        <p className={muted}>
          <Trans>
            This application or its form has changed since it was submitted.{' '}
            <Link href={`${path}/as-submitted`}>See it as it was submitted</Link>.
          </Trans>
        </p>
      )}
      {assessment ? (
        <AssessmentForm path={`${path}/assessment`} nodes={form.nodes} assessment={assessment} />
      ) : (
        <AnswerSummary
          nodes={form.nodes}
          answers={form.answers}
          history={{ path, changed }}
          cardAction={(card) => (
            <AssessmentButton
              path={`${path}/assessment`}
              page={pageIn(url, visiblePages(form.nodes, hidden))?.id}
              card={card}
              hasAssessment={hasAssessment}
            />
          )}
        />
      )}
    </AppLayout>
  );
}
