import { Trans } from '@lingui/react/macro';
import { Fragment, type ReactNode } from 'react';

import { type SourceLookup, useConditionWording } from './conditionWording';
import type { Condition } from './types';

interface Props {
  condition: Condition;
  /** The fields the condition looks at, by their ids. */
  lookup: SourceLookup;
}

/**
 * When a node is shown, set apart from what else is said of it, a rule to a line:
 *
 *     Shown when  Age is at least 18
 *     and         Country is France
 *
 * `lead` stands for “Shown when”, where the condition is one a node had or was given.
 */
export function ConditionSummary({ condition, lookup, lead }: Props & { lead?: ReactNode }) {
  const { clauses } = useConditionWording();
  const { joint, clauses: rules } = clauses(condition, lookup);

  return (
    <div className="mt-1 grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 self-start rounded-control bg-subtle px-3 py-2 text-sm text-fg-muted">
      {rules.map((rule, index) => (
        <Fragment key={index}>
          <span className="text-fg-subtle">
            {index > 0
              ? joint
              : (lead ?? (
                  <Trans comment="On an element of a form that is not always shown, ahead of the first of the rules it is shown under, as in “Shown when Age is at least 18”; the other rules follow on lines of their own, after “and” or “or”">
                    Shown when
                  </Trans>
                ))}
          </span>
          <span className="min-w-0 wrap-anywhere">{rule}</span>
        </Fragment>
      ))}
    </div>
  );
}

/** When a node is shown, within a sentence: `Age is at least 18 and Country is France`. */
export function ConditionSentence({ condition, lookup }: Props) {
  const { clauses } = useConditionWording();
  const { joint, clauses: rules } = clauses(condition, lookup);

  return rules.map((rule, index) => (
    <Fragment key={index}>
      {index > 0 && ` ${joint} `}
      {rule}
    </Fragment>
  ));
}
