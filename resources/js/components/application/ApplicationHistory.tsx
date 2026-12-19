import { Trans, useLingui } from '@lingui/react/macro';
import { ArrowRight } from 'lucide-react';

import { type ApplicationState, ApplicationStateBadge } from '../ApplicationStateBadge';
import { Card } from '../Card';
import { muted } from '../styles';

/** A change of the state of an application. */
export interface Transition {
  id: string;
  from_state: ApplicationState;
  to_state: ApplicationState;
  /** The email address of who made it, if anyone did. The applicant isn't told. */
  user?: string | null;
  /** Why the reviewer made it, which is addressed to the applicant. */
  reason: string | null;
  created_at: string;
}

/** Each change of the state of an application, the first first. */
export function ApplicationHistory({ transitions }: { transitions: Transition[] }) {
  return (
    <Card className="flex flex-col gap-4">
      <h2 className="text-lg font-heading">
        <Trans comment="Heading of the list of the changes of an application's state">History</Trans>
      </h2>
      <ol className="flex flex-col gap-4">
        {transitions.map((transition) => (
          <TransitionItem key={transition.id} transition={transition} />
        ))}
      </ol>
    </Card>
  );
}

function TransitionItem({ transition }: { transition: Transition }) {
  const { t, i18n } = useLingui();
  const date = new Intl.DateTimeFormat(i18n.locale, { dateStyle: 'long', timeStyle: 'short' }).format(
    new Date(transition.created_at),
  );
  const { user, reason } = transition;

  return (
    <li className="flex flex-col gap-1.5">
      <div className="flex flex-wrap items-center gap-2">
        <ApplicationStateBadge state={transition.from_state} />
        <ArrowRight
          role="img"
          aria-label={t({ comment: 'Between the state an application left and the one it went to', message: 'to' })}
          className="size-3.5 text-fg-muted"
        />
        <ApplicationStateBadge state={transition.to_state} />
        <span className={muted}>
          {user ? (
            <Trans comment="After a change of an application's state: {user} made it, on {date}">
              by {user} on {date}
            </Trans>
          ) : (
            date
          )}
        </span>
      </div>
      {reason && <p className="border-l-2 border-line pl-3 text-sm whitespace-pre-line">{reason}</p>}
    </li>
  );
}
