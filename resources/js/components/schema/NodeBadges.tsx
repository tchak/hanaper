import { Trans } from '@lingui/react/macro';

import { Badge } from '../Badge';
import type { SchemaNode } from './types';

/** What a node is marked as next to its label: required, for the reviewers only, a warning. */
export function NodeBadges({ node }: { node: Pick<SchemaNode, 'required' | 'read_only' | 'audience' | 'level'> }) {
  return (
    <>
      {node.required && (
        <Badge>
          <Trans comment="Marks a field of a form that applicants have to fill in">Required</Trans>
        </Badge>
      )}
      {node.read_only && (
        <Badge>
          <Trans comment="Marks a field of a form that only the option picked in another field fills in: applicants see it, and can't change it">
            Read-only
          </Trans>
        </Badge>
      )}
      {node.audience === 'reviewers' && (
        <Badge tone="info">
          <Trans comment="Marks an element of a form that applicants don't see: only the reviewers of their application do">
            Reviewers only
          </Trans>
        </Badge>
      )}
      {node.level === 'warning' && (
        <Badge tone="warning">
          <Trans comment="Marks a notice of a form that warns, rather than explains">Warning</Trans>
        </Badge>
      )}
    </>
  );
}
