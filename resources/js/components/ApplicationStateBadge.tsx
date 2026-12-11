import type { MessageDescriptor } from '@lingui/core';
import { msg } from '@lingui/core/macro';
import { useLingui } from '@lingui/react/macro';

import { Badge, type BadgeTone } from './Badge';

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

const tones: Record<ApplicationState, BadgeTone> = {
  draft: 'neutral',
  submitted: 'info',
  under_review: 'warning',
  approved: 'success',
  rejected: 'danger',
  dismissed: 'neutral',
};

export function ApplicationStateBadge({ state }: { state: ApplicationState }) {
  const { t } = useLingui();

  return <Badge tone={tones[state]}>{t(labels[state])}</Badge>;
}
