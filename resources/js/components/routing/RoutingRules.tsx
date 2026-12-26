import { router } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { ChevronDown, ChevronUp } from 'lucide-react';
import { useState } from 'react';

import { Button } from '../Button';
import { ConfirmDialog } from '../ConfirmDialog';
import { IconButton } from '../IconButton';
import { Link } from '../Link';
import { ConditionSummary } from '../schema/ConditionSummary';
import { type SetOptions, SetOptionsContext } from '../schema/conditionWording';
import type { RouteIssue, RoutingRule } from './types';

interface Props {
  repositoryId: string;
  /** In the order they are gone through. */
  rules: RoutingRule[];
  /** Whether there was too much to compare for all the overlaps between the conditions to be told. */
  hasUncheckedOverlaps: boolean;
  /** What the options that the conditions name are called, for those an option set keeps. */
  setOptions: SetOptions;
}

/** The conditions that send applications to the teams of a repository, the first that is met having the application. */
export function RoutingRules({ repositoryId, rules, hasUncheckedOverlaps, setOptions }: Props) {
  const [isMoving, setMoving] = useState(false);

  function move(rule: RoutingRule, position: number) {
    router.put(
      `/repositories/${repositoryId}/teams/${rule.team.id}/routing-rule/position`,
      { position },
      { preserveScroll: true, onStart: () => setMoving(true), onFinish: () => setMoving(false) },
    );
  }

  return (
    <SetOptionsContext.Provider value={setOptions}>
      <ol className="divide-y divide-line rounded-box border border-line bg-surface">
        {rules.map((rule, index) => (
          <Rule
            key={rule.team.id}
            rule={rule}
            path={`/repositories/${repositoryId}/teams/${rule.team.id}/routing-rule`}
            onMoveUp={index === 0 || isMoving ? null : () => move(rule, index - 1)}
            onMoveDown={index === rules.length - 1 || isMoving ? null : () => move(rule, index + 1)}
          />
        ))}
      </ol>
      {hasUncheckedOverlaps && (
        <p className="text-sm text-warning-soft-fg">
          <Trans comment="Under the list of the conditions that send applications to teams; two conditions overlap when the same application can meet both">
            There is too much to compare in these conditions: some of them may overlap without a warning.
          </Trans>
        </p>
      )}
    </SetOptionsContext.Provider>
  );
}

interface RuleProps {
  rule: RoutingRule;
  path: string;
  /** None when there is nowhere to move it. */
  onMoveUp: (() => void) | null;
  onMoveDown: (() => void) | null;
}

function Rule({ rule, path, onMoveUp, onMoveDown }: RuleProps) {
  const { t, i18n } = useLingui();
  const teamName = rule.team.name;
  const { condition, sources } = rule.condition;
  const others = new Intl.ListFormat(i18n.locale, { style: 'long', type: 'conjunction' }).format(rule.overlapped_by);

  return (
    <li className="flex flex-wrap items-start justify-between gap-x-4 gap-y-2 px-4 py-3">
      <div className="flex min-w-0 flex-col gap-1 text-sm">
        <span className="font-medium wrap-anywhere">{teamName}</span>
        <ConditionSummary
          condition={condition}
          lookup={(id) => sources.find((source) => source.id === id)}
          lead={
            <Trans comment="Under the name of a team, ahead of the first of the rules that send applications to it, as in “When Age is at least 18”; the other rules follow on lines of their own, after “and” or “or”">
              When
            </Trans>
          }
        />
        {rule.issue && (
          <p className="text-error">
            <Issue issue={rule.issue} />
          </p>
        )}
        {rule.overlapped_by.length > 0 && (
          <p className="text-warning-soft-fg">
            <Trans comment="Under the condition that sends applications to a team, when the same applications may meet those of other teams, which come first; {others} lists the names of these teams, as in “Juniors and Seniors”">
              Some applications may also meet the condition of {others}, and go there first.
            </Trans>
          </p>
        )}
      </div>
      <div className="flex shrink-0 items-center gap-2">
        <IconButton
          isDisabled={onMoveUp === null}
          onPress={() => onMoveUp?.()}
          label={t({
            comment:
              'Accessible name of the button that puts the condition of a team ahead of the one before it; {teamName} is the team',
            message: `Move ${teamName} up`,
          })}
          tooltip={t({
            comment: 'Tooltip of the button that puts the condition of a team ahead of the one before it',
            message: 'Move up',
          })}
        >
          <ChevronUp className="size-4" />
        </IconButton>
        <IconButton
          isDisabled={onMoveDown === null}
          onPress={() => onMoveDown?.()}
          label={t({
            comment:
              'Accessible name of the button that puts the condition of a team behind the one after it; {teamName} is the team',
            message: `Move ${teamName} down`,
          })}
          tooltip={t({
            comment: 'Tooltip of the button that puts the condition of a team behind the one after it',
            message: 'Move down',
          })}
        >
          <ChevronDown className="size-4" />
        </IconButton>
        <Link
          href={`${path}/edit`}
          variant="secondary"
          aria-label={t({
            comment:
              'Accessible name of the link that edits the condition that sends applications to a team; {teamName} is the team',
            message: `Edit the condition of ${teamName}`,
          })}
        >
          <Trans comment="Link next to the condition that sends applications to a team, to the page that edits it">
            Edit
          </Trans>
        </Link>
        <ConfirmDialog
          trigger={
            <Button
              variant="secondary"
              aria-label={t({
                comment:
                  'Accessible name of the button that removes the condition that sends applications to a team; {teamName} is the team',
                message: `Remove the condition of ${teamName}`,
              })}
            >
              <Trans comment="Button next to the condition that sends applications to a team; the team stays assigned to the repository">
                Remove
              </Trans>
            </Button>
          }
          title={t`Remove this condition?`}
          confirmLabel={t({
            comment: 'Button that confirms the condition that sends applications to a team should be removed',
            message: 'Remove condition',
          })}
          action={path}
          method="delete"
          options={{ preserveScroll: true }}
        >
          <Trans comment="{teamName} is the team's name">
            No more applications will be sent to the {teamName} team by their answers. It keeps those it has, unless
            their applicants correct them.
          </Trans>
        </ConfirmDialog>
      </div>
    </li>
  );
}

function Issue({ issue }: { issue: RouteIssue }) {
  switch (issue.issue) {
    case 'broken':
      return (
        <Trans comment="Under the condition that sends applications to a team, when it lacks something or looks at a field the form no longer has">
          This condition no longer fits the form, so no application meets it.
        </Trans>
      );
    case 'never_met':
      return (
        <Trans comment="Under the condition that sends applications to a team, when no answers meet it, such as an age both above 65 and below 18">
          No application can meet this condition.
        </Trans>
      );
    case 'rules_never_met':
      return (
        <Trans comment="Under the condition that sends applications to a team, any of whose rules is enough, when no answers meet some of them">
          No application can meet some of these rules.
        </Trans>
      );
  }
}
