import type { MessageDescriptor } from '@lingui/core';
import { msg } from '@lingui/core/macro';
import { useLingui } from '@lingui/react/macro';

export type RepositoryState = 'draft' | 'published' | 'closed';

const labels: Record<RepositoryState, MessageDescriptor> = {
  draft: msg({ comment: 'State of a repository that has never been published', message: 'Draft' }),
  published: msg({ comment: 'State of a repository that is published and open', message: 'Published' }),
  closed: msg({ comment: 'State of a repository that was published and has since been closed', message: 'Closed' }),
};

const colors: Record<RepositoryState, string> = {
  draft: 'bg-zinc-100 text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300',
  published: 'bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-200',
  closed: 'bg-amber-100 text-amber-800 dark:bg-amber-950 dark:text-amber-200',
};

export function RepositoryStateBadge({ state }: { state: RepositoryState }) {
  const { t } = useLingui();

  return <span className={`rounded-full px-2 py-0.5 text-xs font-medium ${colors[state]}`}>{t(labels[state])}</span>;
}
