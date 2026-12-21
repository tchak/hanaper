import { Plural, Trans, useLingui } from '@lingui/react/macro';
import { Trash2 } from 'lucide-react';

import { Button } from '../Button';
import { DatePicker } from '../DatePicker';
import { IconButton } from '../IconButton';
import { NumberField } from '../NumberField';
import { Select, type SelectOption } from '../Select';
import { Switch } from '../Switch';
import {
  arityOf,
  blankRow,
  type Clash,
  clashesOf,
  type ConditionCatalogue,
  type ConditionForm,
  fieldOf,
  isIncomplete,
  isOutOfScope,
  type Placement,
  type RuleRow,
  withOperator,
  withSource,
} from './conditions';
import { ConditionSentence } from './ConditionSummary';
import { type SourceLookup, useConditionWording } from './conditionWording';
import { nextKey } from './nodeForm';
import { nodeTypes } from './nodeTypes';
import { OptionPicker } from './OptionPicker';
import { type ConditionValue, type NeverMet, type Operator, type SchemaNode, setKey } from './types';
import { symbolOf } from './units';
import { useRemovalFocus } from './useRemovalFocus';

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
  const { t } = useLingui();
  const { combinatorName } = useConditionWording();
  const { rows, combinator } = value;
  const clashes = neverMet ? clashesOf(neverMet) : [];
  const lookup: SourceLookup = (id) => nodes.get(id);

  const list = useRemovalFocus(rows.map((row) => row.key));

  function setRow(index: number, row: RuleRow) {
    onChange({ ...value, rows: rows.map((current, at) => (at === index ? row : current)) }, index);
  }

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
        <fieldset className="flex flex-col gap-3">
          <legend className="sr-only">
            <Trans comment="Heading above the rules that show an element of a form">Rules</Trans>
          </legend>
          <div ref={list} className="flex flex-col gap-3">
            {rows.map((row, index) => (
              <div key={row.key} className="grid grid-cols-[5.5rem_1fr] items-start gap-2">
                {index === 1 ? (
                  <Select
                    label={t({
                      comment:
                        'Accessible name of the field that says whether all the rules that show an element of a form have to hold, or any of them',
                      message: 'How the rules are joined',
                    })}
                    isLabelHidden
                    selectedKey={combinator}
                    onSelectionChange={(key) => onChange({ ...value, combinator: key === 'or' ? 'or' : 'and' })}
                    options={[
                      { id: 'and', name: combinatorName('and') },
                      { id: 'or', name: combinatorName('or') },
                    ]}
                  />
                ) : (
                  <span className="px-3 py-2 text-sm text-fg-muted">
                    {index === 0 ? (
                      <Trans comment="To the left of the first of the rules that show an element of a form: the element is shown “when” the rule holds">
                        When
                      </Trans>
                    ) : (
                      combinatorName(combinator)
                    )}
                  </span>
                )}
                <Rule
                  row={row}
                  position={index + 1}
                  onChange={(next) => setRow(index, next)}
                  onRemove={
                    rows.length > 1 ? () => onChange({ ...value, rows: rows.filter((_, at) => at !== index) }) : null
                  }
                  placement={placement}
                  nodes={nodes}
                  catalogue={catalogue}
                  decimals={decimals}
                  error={errors[`condition.${index}`]}
                  clashes={clashes.filter((clash) => clash.rows.includes(index))}
                />
              </div>
            ))}
            <Button
              variant="secondary"
              className="self-start"
              isDisabled={rows.length >= catalogue.max_rules}
              onPress={() => onChange({ ...value, rows: [...rows, blankRow(nextKey(rows))] })}
            >
              <Trans comment="Button that adds a rule to those that show an element of a form">Add rule</Trans>
            </Button>
          </div>
        </fieldset>
      )}
    </>
  );
}

interface RuleProps extends Pick<Props, 'placement' | 'nodes' | 'catalogue' | 'decimals'> {
  row: RuleRow;
  /** Its place among the rules, counted from one. */
  position: number;
  onChange: (row: RuleRow) => void;
  /** None for the only rule of a condition, which is removed by turning the condition off. */
  onRemove: (() => void) | null;
  error: string | undefined;
  /** What keeps the rule from ever being met, alone or along with others. */
  clashes: Clash[];
}

/** A rule: the field it looks at, what it checks of its answer, and what it compares it to when it does. */
function Rule({ row, position, onChange, onRemove, placement, nodes, catalogue, decimals, error, clashes }: RuleProps) {
  const { t, i18n } = useLingui();
  const { operatorName } = useConditionWording();
  const source = row.source === null ? undefined : nodes.get(row.source);
  const field = fieldOf(catalogue, source);
  const arity = arityOf(catalogue, row.operator);
  const isInScope = source === undefined || !isOutOfScope(row, placement);
  const incomplete = isIncomplete(row, catalogue);

  const sources: SelectOption[] = placement.sources.map(({ node, path }) => option(node, path));
  // A field the rule can no longer look at is still what it looks at, until another is picked.
  if (source && !isInScope) sources.push(option(source, []));

  const setValues = (values: ConditionValue[]) => onChange({ ...row, values });
  const [value] = row.values;
  const choices = source?.options?.source === 'inline' ? source.options.items : [];
  const options = choices.map(({ id, label }) => ({ id, name: label }));
  // A choice that leaves its options to an option set has too many to list: they are searched.
  const set = source?.options?.source === 'option_set' ? setKey(source.options) : null;
  // A date and a time, or several options, take the width of the rule.
  const isWide = field?.value_type === 'datetime' || arity.max > 1;

  return (
    <div
      className={`flex min-w-0 flex-col gap-3 rounded-box border p-3 ${error || !isInScope || clashes.length > 0 ? 'border-error' : incomplete ? 'border-warning-line' : 'border-line'}`}
    >
      <div className="flex items-end gap-2">
        <div className="min-w-0 flex-1">
          <Select
            label={t({
              comment: 'Label of the field for the field of a form whose answer a rule looks at',
              message: 'Field',
            })}
            selectedKey={row.source}
            onSelectionChange={(key) => onChange(withSource(row, nodes.get(String(key)), catalogue))}
            options={sources}
            isInvalid={!isInScope}
          />
        </div>
        <IconButton
          isDisabled={onRemove === null}
          onPress={() => onRemove?.()}
          label={t({
            comment:
              'Accessible name of the button that removes one of the rules that show an element of a form; {position} is its place in the list',
            message: `Remove rule ${position}`,
          })}
          tooltip={t({
            comment: 'Tooltip of the button that removes one of the rules that show an element of a form',
            message: 'Remove',
          })}
        >
          <Trash2 className="size-4" />
        </IconButton>
      </div>
      {!isInScope && (
        <p className="text-sm text-error">
          <Trans comment="Under the field a rule looks at, in the properties of an element of a form that applicants see, when only reviewers see that field">
            Only reviewers see this field, so what applicants see can't depend on it.
          </Trans>
        </p>
      )}
      {source && field && (
        <div className={`grid gap-3 ${isWide ? '' : 'grid-cols-2'}`}>
          <div className={arity.max === 0 ? 'col-span-full' : undefined}>
            <Select
              label={t({
                comment:
                  'Label of the field for what a rule checks of the answer to a field of a form, such as “is at least” or “is empty”',
                message: 'Comparison',
              })}
              selectedKey={row.operator}
              onSelectionChange={(key) => onChange(withOperator(row, key as Operator, catalogue))}
              options={field.operators.map((operator) => ({ id: operator, name: operatorName(operator, source.type) }))}
            />
          </div>
          {arity.max > 0 && field.value_type === 'number' && (
            <NumberField
              label={t({
                comment: 'Label of the field for the number a rule compares the answer to a field of a form to',
                message: 'Number',
              })}
              value={typeof value === 'number' ? value : null}
              onChange={(number) => setValues(number === null ? [] : [number])}
              // A whole number can be compared to one with decimals, which has to show as it is.
              formatOptions={{
                maximumFractionDigits:
                  source.type === 'float' || (typeof value === 'number' && !Number.isInteger(value)) ? decimals : 0,
              }}
              unit={source.unit ? symbolOf(i18n, source.unit) : undefined}
              isRequired
            />
          )}
          {arity.max > 0 && field.value_type === 'boolean' && (
            <Select
              label={t({
                comment: 'Label of the field for whether a rule wants a checkbox of a form ticked or not',
                message: 'State',
              })}
              selectedKey={typeof value === 'boolean' ? String(value) : null}
              onSelectionChange={(key) => setValues(key === null ? [] : [key === 'true'])}
              options={[
                {
                  id: 'true',
                  name: t({ comment: 'What a rule wants a checkbox of a form to be', message: 'ticked' }),
                },
                {
                  id: 'false',
                  name: t({ comment: 'What a rule wants a checkbox of a form to be', message: 'not ticked' }),
                },
              ]}
            />
          )}
          {set !== null && arity.max > 0 && (
            <OptionPicker
              label={
                arity.max === 1
                  ? t({
                      comment:
                        'Label of the field for the option of a choice field of a form a rule compares its answer to',
                      message: 'Option',
                    })
                  : t({
                      comment:
                        'Label of the field for the options of a choice field of a form a rule compares its answer to',
                      message: 'Options',
                    })
              }
              selectionMode={arity.max === 1 ? 'single' : 'multiple'}
              nodeId={source.id}
              setId={set}
              value={row.values.map(String)}
              onChange={setValues}
            />
          )}
          {set === null && arity.max === 1 && (field.value_type === 'choice' || field.value_type === 'choices') && (
            <Select
              label={t({
                comment: 'Label of the field for the option of a choice field of a form a rule compares its answer to',
                message: 'Option',
              })}
              selectedKey={typeof value === 'string' ? value : null}
              onSelectionChange={(key) => setValues(key === null ? [] : [String(key)])}
              options={options}
            />
          )}
          {set === null && arity.max > 1 && (
            <Select
              selectionMode="multiple"
              label={t({
                comment: 'Label of the field for the options of a choice field of a form a rule compares its answer to',
                message: 'Options',
              })}
              value={row.values.map(String)}
              onChange={(keys) => setValues(keys.map(String))}
              options={options}
            />
          )}
          {arity.max > 0 && (field.value_type === 'date' || field.value_type === 'datetime') && (
            <DatePicker
              label={t({
                comment: 'Label of the field for the date a rule compares the answer to a date field of a form to',
                message: 'Date',
              })}
              value={typeof value === 'string' ? value : null}
              // A rule tells a time to the minute, which is all of it that is picked.
              onChange={(date) => setValues(date === null ? [] : [date.slice(0, 16)])}
              withTime={field.value_type === 'datetime'}
              isRequired
            />
          )}
        </div>
      )}
      {error && isInScope && <p className="text-sm text-error">{error}</p>}
      {clashes.map((clash) => (
        <p key={JSON.stringify(clash)} className="text-sm text-error">
          <ClashSentence clash={clash} nodes={nodes} />
        </p>
      ))}
      {incomplete && (
        <p className="text-sm text-warning-soft-fg">
          <Trans comment="On a rule that shows an element of a form, while it lacks its field, its comparison or its value: a form can't be published with such a rule">
            To complete
          </Trans>
        </p>
      )}
    </div>
  );
}

/**
 * Why rules are never met together: which of them, by their places, along with the rules of which other nodes, and
 * the field they leave nothing to be. It is told under each of them.
 */
function ClashSentence({ clash, nodes }: { clash: Clash; nodes: ReadonlyMap<string, SchemaNode> }) {
  const { i18n } = useLingui();
  const listed = (items: string[]) =>
    new Intl.ListFormat(i18n.locale, { style: 'long', type: 'conjunction' }).format(items);
  const labelOf = (id: string | null) => (id === null ? undefined : nodes.get(id)?.label) ?? '…';
  const positions = listed(clash.rows.map((row) => String(row + 1)));
  const rules = clash.rows.length;
  const others = listed(clash.nodes.map(labelOf));
  const field = labelOf(clash.field);

  return (
    <>
      {clash.nodes.length === 0 ? (
        <Plural
          value={rules}
          one={`Rule ${positions} can never be met.`}
          other={`Rules ${positions} can never be met together.`}
          comment="Under a rule that shows an element of a form, when no answers meet it, or meet it along with others; {positions} lists the places of these rules among the rules, as in “1 and 3”"
        />
      ) : (
        <Plural
          value={rules}
          one={`Rule ${positions} can never be met along with the rules of ${others}.`}
          other={`Rules ${positions} can never be met along with the rules of ${others}.`}
          comment="Under a rule that shows an element of a form, when no answers meet it along with the rules that show other elements, which have to be shown too; {positions} lists the places of the rules, as in “1 and 3”, and {others} the labels of the other elements, as in “Salary and Address”"
        />
      )}{' '}
      {clash.limited ? (
        <Trans comment="Follows the rules of a form that can never be met; {field} is the label of the field they look at, whose settings, such as a maximum, rule out what they ask of it">
          {field} doesn't take such an answer.
        </Trans>
      ) : (
        <Trans comment="Follows the rules of a form that can never be met together; {field} is the label of the field they look at, of which they ask things no answer is at once, such as being above 65 and below 18">
          {field} can't be all of that at once.
        </Trans>
      )}
    </>
  );
}

/** A field as it is picked: by its label, after those of the sections that hold it. */
function option(node: SchemaNode, path: string[]): SelectOption {
  return { id: node.id, name: [...path, node.label].join(' › '), icon: nodeTypes[node.type].icon };
}
