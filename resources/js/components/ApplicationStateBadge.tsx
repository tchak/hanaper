import type { MessageDescriptor } from '@lingui/core';
import { msg } from '@lingui/core/macro';
import { useLingui } from '@lingui/react/macro';

export type ApplicationState = 'draft' | 'submitted' | 'under_review' | 'approved' | 'rejected' | 'dismissed';

const labels: Record<ApplicationState, MessageDescriptor> = {
  draft: msg({ comment: 'State of an application its owner has started but not sent yet', message: 'Draft' }),
  submitted: msg({ comment: 'State of an application that has been sent and awaits review', message: 'Submitted' }),
  under_review: msg({ comment: 'State of an application that is being examined', message: 'Under review' }),
  approved: msg({ comment: 'State of an application that was examined and accepted', message: 'Approved' }),
  rejected: msg({ comment: 'State of an application that was examined and refused', message: 'Rejected' }),
  dismissed: msg({
    comment: 'State of an application that was closed without being approved or rejected',
    message: 'Dismissed',
  }),
};

const neutral = 'bg-zinc-100 text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300';

const colors: Record<ApplicationState, string> = {
  draft: neutral,
  submitted: 'bg-sky-100 text-sky-800 dark:bg-sky-950 dark:text-sky-200',
  under_review: 'bg-amber-100 text-amber-800 dark:bg-amber-950 dark:text-amber-200',
  approved: 'bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-200',
  rejected: 'bg-red-100 text-red-800 dark:bg-red-950 dark:text-red-200',
  dismissed: neutral,
};

export function ApplicationStateBadge({ state }: { state: ApplicationState }) {
  const { t } = useLingui();

  return (
    <span className={`rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ${colors[state]}`}>
      {t(labels[state])}
    </span>
  );
}
