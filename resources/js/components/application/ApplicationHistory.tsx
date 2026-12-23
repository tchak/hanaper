import { Trans, useLingui } from '@lingui/react/macro';
import { ArrowRight } from 'lucide-react';

import { type ApplicationState, ApplicationStateBadge } from '../ApplicationStateBadge';
import { Card } from '../Card';
import { muted } from '../styles';
import { useDates } from '../../useDates';

/** Something that happened to an application: a change of its state, or corrections that were sent. */
export type HistoryEntry = {
  id: string;
  /** The email address of who did it, if anyone did. The applicant isn't told which reviewer did something. */
  user?: string;
  at: string;
} & (
  | {
      type: 'state_change';
      from_state: ApplicationState;
      to_state: ApplicationState;
      /** Why the reviewer made it, which is addressed to the applicant. */
      reason: string | null;
    }
  /** As whom it was corrected. */
  | { type: 'correction'; role: 'owner' | 'reviewer' }
  /** The fields for the reviewers only were answered, which only the reviewers are told. */
  | { type: 'review' }
);

/** What happened to an application, the first first. */
export function ApplicationHistory({ entries }: { entries: HistoryEntry[] }) {
  return (
    <Card className="flex flex-col gap-4">
      <h2 className="text-lg font-heading">
        <Trans comment="Heading of the list of the changes of an application's state, and of the corrections made to it">
          History
        </Trans>
      </h2>
      <ol className="flex flex-col gap-4">
        {entries.map((entry) => (
          <HistoryItem key={entry.id} entry={entry} />
        ))}
      </ol>
    </Card>
  );
}

function HistoryItem({ entry }: { entry: HistoryEntry }) {
  const { t } = useLingui();
  const date = useDates({ dateStyle: 'long', timeStyle: 'short' }).format(new Date(entry.at));
  const { user } = entry;

  return (
    <li className="flex flex-col gap-1.5">
      <div className="flex flex-wrap items-center gap-2">
        {entry.type === 'correction' ? (
          <span className="text-sm font-medium">
            {entry.role === 'reviewer' ? (
              <Trans comment="In the history of an application: one of its reviewers corrected the applicant's answers">
                Answers corrected by a reviewer
              </Trans>
            ) : (
              <Trans comment="In the history of an application: one of its owners sent corrections to it, once it was submitted">
                Answers corrected
              </Trans>
            )}
          </span>
        ) : entry.type === 'review' ? (
          <span className="text-sm font-medium">
            <Trans comment="In the history of an application, for its reviewers: one of them filled in the fields that only they see">
              Fields for reviewers only answered
            </Trans>
          </span>
        ) : (
          <>
            <ApplicationStateBadge state={entry.from_state} />
            <ArrowRight
              role="img"
              aria-label={t({ comment: 'Between the state an application left and the one it went to', message: 'to' })}
              className="size-3.5 text-fg-muted"
            />
            <ApplicationStateBadge state={entry.to_state} />
          </>
        )}
        <span className={muted}>
          {user ? (
            <Trans comment="After a change of an application's state, or a correction to it: {user} made it, on {date}">
              by {user} on {date}
            </Trans>
          ) : (
            date
          )}
        </span>
      </div>
      {entry.type === 'state_change' && entry.reason && (
        <p className="border-l-2 border-line pl-3 text-sm whitespace-pre-line">{entry.reason}</p>
      )}
    </li>
  );
}
