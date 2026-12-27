import { Trans } from '@lingui/react/macro';
import { useId } from 'react';

import { useDates } from '../../useDates';

type Decided = 'approved' | 'rejected' | 'dismissed';

const tones: Record<Decided, string> = {
  approved: 'border-success-line bg-success-soft text-success-soft-fg',
  rejected: 'border-danger-line bg-danger-soft text-danger-soft-fg',
  dismissed: 'border-line bg-subtle text-fg',
};

export interface Decision {
  state: Decided;
  decided_at: string;
  /** Why the reviewers decided so, which they may leave out of an approval. */
  reason: string | null;
}

/** How the review of the applicant's application ended, and why. */
export function ApplicationDecision({ decision: { state, decided_at, reason } }: { decision: Decision }) {
  const heading = useId();
  const date = useDates({ dateStyle: 'long' }).format(new Date(decided_at));

  return (
    <div
      role="region"
      aria-labelledby={heading}
      className={`flex flex-col gap-2 rounded-box border px-4 py-3 ${tones[state]}`}
    >
      <h2 id={heading} className="font-heading">
        {state === 'approved' && (
          <Trans comment="Heading above the reason of a decision on the user's application; {date} is when it was made">
            Your application was approved on {date}
          </Trans>
        )}
        {state === 'rejected' && (
          <Trans comment="Heading above the reason of a decision on the user's application; {date} is when it was made">
            Your application was rejected on {date}
          </Trans>
        )}
        {state === 'dismissed' && (
          <Trans comment="Heading above the reason of a decision on the user's application, closed without being approved or rejected; {date} is when it was made">
            Your application was dismissed on {date}
          </Trans>
        )}
      </h2>
      {reason && <p className="text-sm whitespace-pre-line">{reason}</p>}
    </div>
  );
}
