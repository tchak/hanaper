import { Trans } from '@lingui/react/macro';

import { Switch } from '../Switch';
import { blankRow, clashesOf, type ConditionCatalogue, type ConditionForm, type Placement } from './conditions';
import { ConditionSentence } from './ConditionSummary';
import type { SourceLookup } from './conditionWording';
import { RuleList } from './RuleList';
import { useSchemaEditor } from './SchemaEditorContext';
import type { NeverMet, SchemaNode } from './types';

interface Props {
  value: ConditionForm;
  /** Takes the condition as it was edited and, when only one of its rules was, the place of that rule. */
  onChange: (value: ConditionForm, edited?: number) => void;
  /** What the rules can look at from where the node is, and what it is shown under already. */
  placement: Placement;
  /** Every node of the schema, by its id. */
  nodes: ReadonlyMap<string, SchemaNode>;
  catalogue: ConditionCatalogue;
  /** How many decimals a decimal number keeps. */
  decimals: number;
  /** What the server refused: of the condition under `condition`, and of a rule under its place, as `condition.0`. */
  errors: Record<string, string>;
  /** What keeps the condition from ever being met, as long as it is the one the server told this of. */
  neverMet: NeverMet | null;
}

/**
 * When a node is shown: the conditions of the nodes that hold it, which it can't change, then its own, as rules that
 * all have to hold or any of which is enough.
 */
export function ConditionEditor({ value, onChange, placement, nodes, catalogue, decimals, errors, neverMet }: Props) {
  const { repositoryId } = useSchemaEditor();
  const { rows } = value;
  const clashes = neverMet ? clashesOf(neverMet) : [];
  const lookup: SourceLookup = (id) => nodes.get(id);

  return (
    <>
      {placement.conditioned.length > 0 && (
        <div className="flex flex-col gap-2 rounded-box bg-subtle px-4 py-3 text-sm text-fg-muted">
          <p>
            <Trans comment="In the properties of an element of a form, above the list of the sections that hold it and are themselves only shown under a condition">
              It is only shown when what holds it is:
            </Trans>
          </p>
          <ul className="flex list-disc flex-col gap-1 pl-5">
            {placement.conditioned.map(
              ({ id, label, condition }) =>
                condition && (
                  <li key={id} className="wrap-anywhere">
                    <Trans comment="{label} is a section of a form, and the element that follows the condition it is shown under, as in “Age is at least 18 and Country is France”">
                      <span className="font-medium text-fg">{label}</span> is shown when{' '}
                      <ConditionSentence condition={condition} lookup={lookup} />
                    </Trans>
                  </li>
                ),
            )}
          </ul>
        </div>
      )}

      <Switch
        isSelected={value.enabled}
        onChange={(enabled) =>
          onChange({ ...value, enabled, rows: enabled && rows.length === 0 ? [blankRow(0)] : rows })
        }
        description={
          placement.conditioned.length > 0 ? (
            <Trans comment="Under the switch that gives an element of a form a condition, when the sections that hold it have one already">
              Its rules come on top of those above.
            </Trans>
          ) : (
            <Trans comment="Under the switch that gives an element of a form a condition">
              Without one, it is always shown.
            </Trans>
          )
        }
      >
        <Trans comment="Switch in the properties of an element of a form: the element is only shown, and filled in, when the answers given before it meet some rules">
          Show it only under a condition
        </Trans>
      </Switch>

      {errors.condition && (
        <p role="alert" className="text-sm text-error">
          {errors.condition}
        </p>
      )}

      {value.enabled && neverMet && (
        <p className="text-sm text-error">
          {neverMet.issue === 'never_shown' ? (
            <Trans comment="Above the rules that show an element of a form, when no answers meet them, such as an age both above 65 and below 18: a form can't be published with such rules">
              These rules can never be met: the element is never shown.
            </Trans>
          ) : (
            <Trans comment="Above the rules that show an element of a form, any of which is enough, when no answers meet some of them, such as an age below zero: a form can't be published with such rules">
              Some of these rules can never be met.
            </Trans>
          )}
        </p>
      )}

      {value.enabled && (
        <RuleList
          value={value}
          onChange={onChange}
          sources={placement.sources}
          nodes={nodes}
          catalogue={catalogue}
          decimals={decimals}
          errors={errors}
          clashes={clashes}
          optionsUrl={(id) => `/repositories/${repositoryId}/nodes/${id}/options`}
          outOfScope={
            <Trans comment="Under the field a rule looks at, in the properties of an element of a form that applicants see, when only reviewers see that field">
              Only reviewers see this field, so what applicants see can't depend on it.
            </Trans>
          }
        />
      )}
    </>
  );
}
