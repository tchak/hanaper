import { Trans, useLingui } from '@lingui/react/macro';

import { AnswerSummary } from '../../components/application/AnswerSummary';
import { ApplicationForm } from '../../components/application/ApplicationForm';
import type { SentAnswers } from '../../components/application/answers';
import { type ApplicationState, ApplicationStateBadge } from '../../components/ApplicationStateBadge';
import { Breadcrumb, Breadcrumbs } from '../../components/Breadcrumbs';
import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { Select, type SelectOption } from '../../components/Select';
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
  };
  /** The repository the application was made to. */
  repository: {
    name: string;
    description: string | null;
    /** False once the repository is closed, which keeps a draft from being submitted. */
    accepts_applications: boolean;
  };
  organization: {
    name: string;
  };
  /** The repository's teams, one of which a draft is submitted to. Empty when it can't be submitted. */
  teams: SelectOption[];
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
  can: {
    submit: boolean;
    /** Whether the user can change the answers: an owner can, until the application is submitted. */
    write: boolean;
  };
}

export default function Show({ application, repository, organization, teams, form, can }: Props) {
  const { t, i18n } = useLingui();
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
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-2">
          <span className={muted}>{organization.name}</span>
          <h1 className="text-2xl font-heading">{name}</h1>
          {repository.description && (
            <p className={`${muted} max-w-prose whitespace-pre-line`}>{repository.description}</p>
          )}
        </div>
        {can.submit && teams.length > 0 && (
          <ConfirmDialog
            trigger={
              <Button>
                <Trans comment="Button on a draft application's page that sends it, as for a job or a grant">
                  Submit
                </Trans>
              </Button>
            }
            title={t`Submit this application?`}
            confirmLabel={t({
              comment: 'Button that confirms a draft application should be sent',
              message: 'Submit application',
            })}
            confirmVariant="primary"
            action={`/applications/${application.id}/submission`}
            method="post"
            fields={
              <Select
                label={t({
                  comment: 'Label of the field that picks the team an application is submitted to',
                  message: 'Team',
                })}
                placeholder={t({
                  comment: 'Placeholder of the field that picks the team an application is submitted to',
                  message: 'Choose a team',
                })}
                name="team_id"
                options={teams}
                isRequired
              />
            }
          >
            <Trans comment="{name} is the name of the repository the application is made to">
              Choose the team that will review your application to {name}. Once submitted, it can't go back to being a
              draft.
            </Trans>
          </ConfirmDialog>
        )}
      </div>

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

      {can.submit && teams.length === 0 && (
        <Card>
          <p className={muted}>
            <Trans>This application can't be submitted yet: the repository has no team to review it.</Trans>
          </p>
        </Card>
      )}

      {application.state === 'draft' && !repository.accepts_applications && (
        <Card>
          <p className={muted}>
            <Trans>This repository is closed and no longer accepts applications.</Trans>
          </p>
        </Card>
      )}

      {can.write ? (
        <ApplicationForm
          application={application.id}
          nodes={form.nodes}
          answers={form.answers}
          listed={form.listed}
          fewOptions={form.few_options}
          maxRows={form.max_rows}
        />
      ) : (
        <AnswerSummary nodes={form.nodes} answers={form.answers} />
      )}
    </AppLayout>
  );
}
