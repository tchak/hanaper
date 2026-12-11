import type { MessageDescriptor } from '@lingui/core';
import { msg } from '@lingui/core/macro';
import { useLingui } from '@lingui/react/macro';

import { Badge, type BadgeTone } from './Badge';

export type RepositoryState = 'draft' | 'published' | 'closed';

const labels: Record<RepositoryState, MessageDescriptor> = {
  draft: msg({ comment: 'State of a repository that has never been published', message: 'Draft' }),
  published: msg({ comment: 'State of a repository that is published and open', message: 'Published' }),
  closed: msg({ comment: 'State of a repository that was published and has since been closed', message: 'Closed' }),
};

const tones: Record<RepositoryState, BadgeTone> = {
  draft: 'neutral',
  published: 'success',
  closed: 'warning',
};

export function RepositoryStateBadge({ state }: { state: RepositoryState }) {
  const { t } = useLingui();

  return <Badge tone={tones[state]}>{t(labels[state])}</Badge>;
}
