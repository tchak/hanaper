import { useForm } from '@inertiajs/react';
import { Trans } from '@lingui/react/macro';
import { type FormEvent, useMemo, useRef, useState } from 'react';

import { Button } from '../Button';
import { Card } from '../Card';
import { Link } from '../Link';
import {
  blankRow,
  clashesOf,
  type ConditionCatalogue,
  type ConditionForm,
  conditionOf,
  formOf,
  isSameCondition,
  nodesById,
  sourcesAmong,
} from '../schema/conditions';
import { type SetOptions, SetOptionsContext } from '../schema/conditionWording';
import { staleFields } from '../schema/nodeForm';
import { RuleList } from '../schema/RuleList';
import type { Condition, SchemaNode } from '../schema/types';
import { muted } from '../styles';
import type { NamedTeam, RouteIssue } from './types';

export interface RoutingRuleFormProps {
  repositoryId: string;
  team: NamedTeam;
  /** None for a team that has no condition yet. */
  condition: Condition | null;
  /** What is wrong with the condition as it was saved. */
  issue: RouteIssue | null;
  /** The pages of the form that applications are answering. */
  nodes: SchemaNode[];
  /** The ids of the fields the condition can look at. */
  sources: string[];
  /** What a condition can be. */
  conditions: ConditionCatalogue;
  /** What the options that the condition names are called, for those an option set keeps. */
  set_options: SetOptions;
  /** How many decimals a decimal number keeps. */
  decimals: number;
}

/** The form that says which of the applications to a repository go to one of its teams. */
export function RoutingRuleForm({
  repositoryId,
  team,
  condition,
  issue,
  nodes,
  conditions,
  set_options,
  decimals,
  ...props
}: RoutingRuleFormProps) {
  const teams = `/repositories/${repositoryId}/teams`;
  const teamName = team.name;
  const fields = useRef<HTMLDivElement>(null);
  const [saved] = useState<ConditionForm>(() =>
    condition ? formOf(condition) : { enabled: true, combinator: 'and', rows: [blankRow(0)] },
  );
  const form = useForm<{ condition: ConditionForm }>({ condition: saved });
  const byId = useMemo(() => nodesById(nodes), [nodes]);
  const sources = useMemo(() => sourcesAmong(nodes, props.sources), [nodes, props.sources]);
  const errors: Record<string, string> = form.errors;
  const value = form.data.condition;
  // What the server told of the condition holds of the one it has, not of one that is being changed.
  const known = isSameCondition(value, saved) ? issue : null;
  const clashes = known === null || known.issue === 'broken' ? [] : clashesOf(known);

  if (sources.length === 0 && condition === null) {
    return (
      <Card className="max-w-2xl">
        <p className={muted}>
          <Trans>
            The form has no field to send applications to a team by: it takes a number, a date, a choice or a switch
            that applicants fill in, outside of the blocks they fill in several times.
          </Trans>
        </p>
      </Card>
    );
  }

  function change(condition: ConditionForm, edited?: number) {
    if (form.processing) return;

    form.setData({ condition });

    const stale = staleFields(Object.keys(errors), 'condition', edited);
    // Without a field to clear, every error would be.
    if (stale.length > 0) form.clearErrors(...(stale as 'condition'[]));
  }

  /**
   * Keeps the buttons where they are while one is pressed. Pressing one leaves the number that was being typed, which
   * can take away what was told of its rule: the button would move from under the pointer, and the press would be lost.
   */
  function holdStill() {
    const held = fields.current;
    if (!held) return;

    const release = () => requestAnimationFrame(() => held.style.removeProperty('height'));

    held.style.height = `${held.offsetHeight}px`;
    window.addEventListener('pointerup', release, { once: true });
    window.addEventListener('pointercancel', release, { once: true });
  }

  function submit(event: FormEvent) {
    event.preventDefault();

    if (form.processing) return;

    form.transform((data) => ({ condition: conditionOf(data.condition) }) as unknown as typeof data);
    form.put(`${teams}/${team.id}/routing-rule`);
  }

  return (
    <SetOptionsContext.Provider value={set_options}>
      <Card className="max-w-2xl">
        <form onSubmit={submit} className="flex flex-col gap-4">
          <p className={muted}>
            <Trans comment="Above the rules that send applications to a team; {teamName} is the team's name">
              A submitted application goes to the {teamName} team when its answers meet these rules, unless it meets the
              condition of a team that comes first.
            </Trans>
          </p>
          <div ref={fields} className="flex flex-col gap-4">
            {errors.condition && (
              <p role="alert" className="text-sm text-error">
                {errors.condition}
              </p>
            )}
            <RuleList
              value={value}
              onChange={change}
              sources={sources}
              nodes={byId}
              catalogue={conditions}
              decimals={decimals}
              errors={errors}
              clashes={clashes}
              optionsUrl={(id) => `/repositories/${repositoryId}/nodes/${id}/options?active=true`}
              outOfScope={
                <Trans comment="Under the field that a rule which sends applications to a team looks at, when the field can't be used for that, or no longer can">
                  Applications can't be sent to a team by the answer to this field.
                </Trans>
              }
            />
          </div>
          <div className="flex flex-wrap items-center gap-3" onPointerDownCapture={holdStill}>
            <Button type="submit" isPending={form.processing}>
              <Trans comment="Button that saves the condition that sends applications to a team">Save condition</Trans>
            </Button>
            <Link href={teams} variant="secondary">
              <Trans comment="Link that leaves the page where the condition that sends applications to a team is edited, without saving it">
                Cancel
              </Trans>
            </Link>
          </div>
        </form>
      </Card>
    </SetOptionsContext.Provider>
  );
}
