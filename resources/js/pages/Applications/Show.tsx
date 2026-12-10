import { Trans, useLingui } from '@lingui/react/macro';

import { type ApplicationState, ApplicationStateBadge } from '../../components/ApplicationStateBadge';
import { Button } from '../../components/Button';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { AppLayout } from '../../layouts/AppLayout';

interface Props {
  application: {
    id: string;
    state: ApplicationState;
    created_at: string;
    /** Null until the application is submitted. */
    submitted_at: string | null;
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
  can: {
    submit: boolean;
  };
}

const muted = 'text-sm text-zinc-600 dark:text-zinc-400';
const card = 'rounded-lg border border-zinc-200 bg-white p-6 dark:border-zinc-800 dark:bg-zinc-900';

export default function Show({ application, repository, organization, can }: Props) {
  const { t, i18n } = useLingui();
  const { name } = repository;
  const dates = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long' });
  const startedOn = dates.format(new Date(application.created_at));
  const submittedOn = application.submitted_at && dates.format(new Date(application.submitted_at));

  return (
    <AppLayout title={name}>
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-2">
          <span className={muted}>{organization.name}</span>
          <h1 className="text-2xl font-semibold">{name}</h1>
          {repository.description && <p className={`${muted} whitespace-pre-line`}>{repository.description}</p>}
        </div>
        {can.submit && (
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
          >
            <Trans comment="{name} is the name of the repository the application is made to">
              Your application to {name} will be sent. Once submitted, it can't go back to being a draft.
            </Trans>
          </ConfirmDialog>
        )}
      </div>

      <dl className={`${card} grid grid-cols-[max-content_1fr] items-center gap-x-6 gap-y-3 text-sm`}>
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
      </dl>

      {application.state === 'draft' && !repository.accepts_applications && (
        <p className={`${card} ${muted}`}>
          <Trans>This repository is closed and no longer accepts applications.</Trans>
        </p>
      )}
    </AppLayout>
  );
}
