import { Trans } from '@lingui/react/macro';

import { Badge } from '../Badge';
import { ConditionSummary } from './ConditionSummary';
import { useSchema } from './SchemaEditorContext';
import type { Condition, SchemaNode } from './types';

/** What is wrong with the condition of a node, next to its label. A change anywhere in the schema can change it. */
export function ConditionMarks({ node }: { node: SchemaNode }) {
  const { hasConditionToComplete, neverMet } = useSchema();
  const issue = neverMet(node);

  return (
    <>
      {hasConditionToComplete(node) && (
        <Badge tone="warning">
          <Trans comment="Marks an element of a form whose condition lacks something, such as the field it looks at, which was removed">
            Condition to complete
          </Trans>
        </Badge>
      )}
      {issue && (
        <Badge tone="danger">
          {issue.issue === 'never_shown' ? (
            <Trans comment="Marks an element of a form that is only shown under a condition that no answers meet, such as an age both above 65 and below 18">
              Never shown
            </Trans>
          ) : (
            <Trans comment="Marks an element of a form that is shown when any of several rules is met, one of which no answers meet, such as an age below zero">
              Rule never met
            </Trans>
          )}
        </Badge>
      )}
    </>
  );
}

/** When a node is shown, as the fields its condition looks at are now. */
export function NodeCondition({ condition }: { condition: Condition }) {
  const { byId } = useSchema();

  return <ConditionSummary condition={condition} lookup={(id) => byId.get(id)} />;
}
