import { Trans, useLingui } from '@lingui/react/macro';
import { ArrowRight } from 'lucide-react';
import { useId } from 'react';

import { type ApplicationState, ApplicationStateBadge } from '../ApplicationStateBadge';
import { Card } from '../Card';
import { Link } from '../Link';
import { muted } from '../styles';
import { useDates } from '../../useDates';

interface Entry {
  id: string;
  /** The email address of who did it, if anyone did. The applicant isn't told which reviewer did something. */
  user?: string;
  at: string;
}

/** Corrections that were sent, or a review that was submitted: what it changed has a page of its own. */
export type MergeEntry = Entry &
  (
    | {
        type: 'correction';
        /** As whom it was corrected. */
        role: 'owner' | 'reviewer';
        /** The team that the corrected answers sent the application to, when it changed, which only reviewers are told. */
        team?: string;
      }
    /** The fields for the reviewers only were answered, which only the reviewers are told. */
    | { type: 'review' }
  );

/** The application was moved, or its answers tell its team again, which only the reviewers are told. */
type HandoverEntry = Entry & {
  type: 'handover';
  cause: 'move' | 'automatic_routing' | 'undo';
  /** The team it left, and the one it went to, which may be the same. None for a team that was deleted since. */
  from_team: string | null;
  to_team: string | null;
};

/** Something that happened to an application: a change of its state or of its team, or a merge of what somebody changed of it. */
export type HistoryEntry =
  | MergeEntry
  | HandoverEntry
  | (Entry & {
      type: 'state_change';
      from_state: ApplicationState;
      to_state: ApplicationState;
      /** Why the reviewer made it, which is addressed to the applicant. */
      reason: string | null;
      /** Whether nobody made it: the application went on by itself once it was submitted. */
      automatic: boolean;
      /** The team that its answers sent the application to as it was submitted, which only reviewers are told. */
      team?: string;
    });

interface Props {
  entries: HistoryEntry[];
  /** The address of the application, for whoever reads. */
  path: string;
}

/** What happened to an application, the first first. */
export function ApplicationHistory({ entries, path }: Props) {
  return (
    <Card className="flex flex-col gap-4">
      <h2 className="text-lg font-heading">
        <Trans comment="Heading of the list of the changes of an application's state, and of the corrections made to it">
          History
        </Trans>
      </h2>
      <ol className="flex flex-col gap-4">
        {entries.map((entry) => (
          <HistoryItem key={entry.id} entry={entry} path={path} />
        ))}
      </ol>
    </Card>
  );
}

function HistoryItem({ entry, path }: { entry: HistoryEntry; path: string }) {
  const { t } = useLingui();
  const id = useId();

  return (
    <li className="flex flex-col gap-1.5">
      <div className="flex flex-wrap items-center gap-2">
        <div id={id} className="flex flex-wrap items-center gap-2">
          {entry.type === 'state_change' ? (
            <>
              <ApplicationStateBadge state={entry.from_state} />
              <ArrowRight
                role="img"
                aria-label={t({
                  comment: 'Between the state an application left and the one it went to',
                  message: 'to',
                })}
                className="size-3.5 text-fg-muted"
              />
              <ApplicationStateBadge state={entry.to_state} />
            </>
          ) : (
            <span className="text-sm font-medium">
              {entry.type === 'handover' ? <HandoverName cause={entry.cause} /> : <MergeName entry={entry} />}
            </span>
          )}
          <DoneBy user={entry.user} at={entry.at} automatic={entry.type === 'state_change' && entry.automatic} />
        </div>
        {(entry.type === 'correction' || entry.type === 'review') && (
          <Link href={`${path}/changesets/${entry.id}`} aria-describedby={id} className="text-sm">
            <Trans comment="Link next to a correction in the history of an application, to the answers it changed">
              See what changed
            </Trans>
          </Link>
        )}
      </div>
      {(entry.type === 'state_change' || entry.type === 'correction') && entry.team && (
        <SentToTeam teamName={entry.team} />
      )}
      {entry.type === 'handover' && entry.from_team !== entry.to_team && (
        <p className="flex flex-wrap items-center gap-2 text-sm">
          <TeamName name={entry.from_team} />
          <ArrowRight
            role="img"
            aria-label={t({ comment: 'Between the team an application left and the one it went to', message: 'to' })}
            className="size-3.5 text-fg-muted"
          />
          <TeamName name={entry.to_team} />
        </p>
      )}
      {entry.type === 'state_change' && entry.reason && (
        <p className="border-l-2 border-line pl-3 text-sm whitespace-pre-line">{entry.reason}</p>
      )}
    </li>
  );
}

function HandoverName({ cause }: Pick<HandoverEntry, 'cause'>) {
  switch (cause) {
    case 'move':
      return (
        <Trans comment="In the history of an application, for its reviewers: one of them moved it to another team">
          Moved to another team
        </Trans>
      );
    case 'undo':
      return (
        <Trans comment="In the history of an application, for its reviewers: the one who moved it to another team took that back">
          Move undone
        </Trans>
      );
    case 'automatic_routing':
      return (
        <Trans comment="In the history of an application, for its reviewers: one of them had its answers tell its team again, once it had been moved">
          Back to automatic routing
        </Trans>
      );
  }
}

function TeamName({ name }: { name: string | null }) {
  return (
    name ?? (
      <span className={muted}>
        <Trans comment="In the history of an application, in place of the name of a team that was deleted since">
          Deleted team
        </Trans>
      </span>
    )
  );
}

function SentToTeam({ teamName }: { teamName: string }) {
  return (
    <p className="text-sm">
      <Trans comment="In the history of an application, for its reviewers, under its submission or a correction: its answers sent it to a team, or to another one; {teamName} is that team">
        The application went to the {teamName} team.
      </Trans>
    </p>
  );
}

/** What was merged, as the history names it. */
export function MergeName({ entry }: { entry: MergeEntry }) {
  if (entry.type === 'review') {
    return (
      <Trans comment="In the history of an application, for its reviewers: one of them filled in the fields that only they see">
        Fields for reviewers only answered
      </Trans>
    );
  }

  return entry.role === 'reviewer' ? (
    <Trans comment="In the history of an application: one of its reviewers corrected the applicant's answers">
      Answers corrected by a reviewer
    </Trans>
  ) : (
    <Trans comment="In the history of an application: one of its owners sent corrections to it, once it was submitted">
      Answers corrected
    </Trans>
  );
}

/** When something was done, and by whom when the reader is told, or that nobody did it. */
export function DoneBy({ user, at, automatic }: Pick<Entry, 'user' | 'at'> & { automatic?: boolean }) {
  const date = useDates({ dateStyle: 'long', timeStyle: 'short' }).format(new Date(at));

  return (
    <span className={muted}>
      {user ? (
        <Trans comment="After a change of an application's state, or a correction to it: {user} made it, on {date}">
          by {user} on {date}
        </Trans>
      ) : automatic ? (
        <Trans comment="After a change of an application's state that nobody made: it was put under review, or approved, as it was submitted, on {date}">
          automatically on {date}
        </Trans>
      ) : (
        date
      )}
    </span>
  );
}
