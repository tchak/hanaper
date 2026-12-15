import { useForm } from '@inertiajs/react';
import { now, toCalendarDateTime, today } from '@internationalized/date';
import { Trans, useLingui } from '@lingui/react/macro';
import { ArrowDown, ArrowUp, Trash2 } from 'lucide-react';
import { type FormEvent, type ReactNode, useId, useMemo, useState } from 'react';
import { FormValidationContext, Group } from 'react-aria-components';

import { Button } from '../Button';
import { DatePicker } from '../DatePicker';
import { Drawer } from '../Drawer';
import { IconButton } from '../IconButton';
import { NumberField } from '../NumberField';
import { Select, type SelectOption, type SelectSection } from '../Select';
import { Switch } from '../Switch';
import { Tab, TabList, TabPanel, Tabs } from '../Tabs';
import { TextField } from '../TextField';
import { ConditionEditor } from './ConditionEditor';
import {
  type ConditionCatalogue,
  type ConditionForm,
  conditionOf,
  formOf,
  isIncomplete,
  isSameCondition,
  nodesById,
  placementOf,
} from './conditions';
import { familyOf, fieldFamilies, nodeTypes } from './nodeTypes';
import { type AudienceLock, hasOptions, isText, type NodeType, type SchemaLimits, type SchemaNode } from './types';
import { convert, dimensions, nameOf, symbolOf, type Unit, type UnitRatio } from './units';

/**
 * The node whose properties are open: one to add at a place, or one of the schema, with the other types it can be
 * given, and the type and the unit it was published with, if it was. Its lock says whether it has to be for the
 * reviewers only.
 */
export type DrawerTarget = { lock: AudienceLock | null } & (
  | { mode: 'add'; type: NodeType; parent: string | null; after: string | null }
  | { mode: 'edit'; node: SchemaNode; retypes: NodeType[]; published: NodeType | null; publishedUnit: Unit | null }
);

interface OptionRow {
  /** Tells the rows apart while they are edited: a new option has no id yet. */
  key: number;
  id: string | null;
  label: string;
  value: string;
}

interface NodeFormData {
  kind: NodeType;
  label: string;
  description: string;
  audience: SchemaNode['audience'];
  required: boolean;
  max_length: number | null;
  /** Whether the number or the date has bounds. Turned off, they are emptied. */
  bounded: boolean;
  min: number | null;
  max: number | null;
  /** What a number and its bounds are counted in, if anything. */
  unit: Unit | null;
  /** The bounds of a date, written out: `2024-05-10`, or `2024-05-10T14:30:00` with a time. */
  earliest: string | null;
  latest: string | null;
  past: boolean;
  level: 'info' | 'warning';
  options: OptionRow[];
  condition: ConditionForm;
}

interface Props {
  repositoryId: string;
  /** The schema the node is in, or is added to. */
  nodes: SchemaNode[];
  limits: SchemaLimits;
  /** What a condition can be. */
  conditions: ConditionCatalogue;
  /** The units a number can be counted in. */
  units: UnitRatio[];
  /** None while the drawer is closed. */
  target: DrawerTarget | null;
  onClose: () => void;
}

/** The drawer that holds the properties of a node. Nothing is saved until its form is submitted. */
export function NodeDrawer({ target, onClose, ...props }: Props) {
  return (
    <Drawer
      isOpen={target !== null}
      onOpenChange={(isOpen) => !isOpen && onClose()}
      title={
        target?.mode === 'add' ? (
          <Trans comment="Title of the panel where the properties of a new element of a form are filled in">
            New element
          </Trans>
        ) : (
          <Trans comment="Title of the panel where the properties of an element of a form are changed">
            Properties
          </Trans>
        )
      }
    >
      {target && <NodeForm {...props} target={target} onClose={onClose} />}
    </Drawer>
  );
}

const withoutDecimals = { maximumFractionDigits: 0 };

function NodeForm({
  repositoryId,
  nodes,
  limits,
  conditions,
  units,
  target,
  onClose,
}: Props & { target: DrawerTarget }) {
  const { t, i18n } = useLingui();
  const form = useForm<NodeFormData>(initialData(target));
  const [tab, setTab] = useState('general');
  const { data } = form;
  const type = data.kind;
  const { icon: Icon, name } = nodeTypes[type];
  // The type the node has in the schema, and the one it was published with.
  const saved = target.mode === 'edit' ? target.node.type : null;
  const published = target.mode === 'edit' ? target.published : null;

  // Only what applicants fill in has a family, as opposed to what holds or explains other nodes.
  const family = familyOf(type);
  const isField = family !== undefined;
  // A field that was never published takes any family.
  const families =
    saved && !published ? fieldFamilies.filter((option) => option === family || allows(option.base)) : [];
  // One that was only becomes text, and comes back from it until that is published: to the type it is back to.
  const beforeText =
    published && saved && !isText(published) && allows('text') ? (isText(saved) ? published : saved) : null;
  // Whether there is anything to say of the kind of answer the field takes: another type, or its family's setting.
  const hasTypeSettings = families.length > 1 || beforeText !== null || family?.variant !== undefined;
  const numberFormat = type === 'float' ? { maximumFractionDigits: limits.decimals } : withoutDecimals;
  const ratioOf = (unit: Unit | null) => units.find((ratio) => ratio.unit === unit);
  // A number that was published with a unit keeps one of its dimension, which the answers it was given convert to.
  const publishedUnit = target.mode === 'edit' ? target.publishedUnit : null;
  const keptDimension = ratioOf(publishedUnit)?.dimension;
  const unitOptions = keptDimension
    ? units.filter(({ dimension }) => dimension === keptDimension).map(({ unit }) => unitOption(unit))
    : [
        {
          id: 'none',
          name: t({
            comment: 'First option of the list of units of a number field of a form: the number is counted in nothing',
            message: 'No unit',
          }),
        },
        ...unitSections(),
      ];
  const boundUnit = data.unit ? symbolOf(i18n, data.unit) : undefined;
  const withTime = type === 'datetime';
  // A date in the past can't be bounded past today, or now.
  const pastLimit = data.past ? present(withTime) : null;
  // The server also says, under `node`, what it refuses that no field can correct.
  const errors: Record<string, string> = form.errors;
  const fields = Object.keys(errors).filter((field) => field !== 'node');
  const byId = useMemo(() => nodesById(nodes), [nodes]);
  const placement = placementOf(
    nodes,
    target.mode === 'edit' ? { id: target.node.id } : { parent: target.parent, after: target.after },
    data.audience,
    conditions,
  );
  // Only a node with a field ahead of it to look at can be given a condition, and one that has one keeps it at hand.
  const isConditional = placement.sources.length > 0 || placement.conditioned.length > 0 || data.condition.enabled;
  const hasRuleToComplete = data.condition.enabled && data.condition.rows.some((row) => isIncomplete(row, conditions));

  function set<Field extends keyof NodeFormData>(field: Field, value: NodeFormData[Field]) {
    form.setData((current) => ({ ...current, [field]: value }));
    form.clearErrors(field);
  }

  function unitOption(unit: Unit): SelectOption {
    return { id: unit, name: nameOf(i18n, unit) };
  }

  /** The units, each dimension's under its heading. */
  function unitSections(): SelectSection[] {
    const sections: SelectSection[] = [];

    for (const { unit, dimension } of units) {
      const id = `dimension:${dimension}`;
      if (sections.at(-1)?.id !== id) sections.push({ id, title: t(dimensions[dimension]), options: [] });

      sections.at(-1)?.options.push(unitOption(unit));
    }

    return sections;
  }

  /** Whether the node can be given the type: any for a new one, and what the server allows another. */
  function allows(kind: NodeType): boolean {
    return target.mode === 'add' || kind === target.node.type || target.retypes.includes(kind);
  }

  function retype(kind: NodeType) {
    form.setData((current) => {
      const next = {
        ...current,
        kind,
        // An integer keeps within the bounds the decimal number had.
        ...(current.kind === 'float' && kind === 'integer'
          ? {
              min: current.min === null ? null : Math.ceil(current.min),
              max: current.max === null ? null : Math.floor(current.max),
            }
          : {}),
        ...castDates(current, kind),
        // A choice needs at least one option.
        options: hasOptions(kind) && current.options.length === 0 ? [blankOption(0)] : current.options,
      };
      const bounds = boundsOf(kind) === 'number' ? [next.min, next.max] : [next.earliest, next.latest];
      // A range that is being filled in stays open while the type keeps to numbers, or to dates.
      const staysOpen = current.bounded && boundsOf(kind) === boundsOf(current.kind);

      return { ...next, bounded: staysOpen || bounds.some((bound) => bound !== null) };
    });
    form.clearErrors('kind', 'min', 'max', 'earliest', 'latest');
  }

  /** Counts the bounds in the unit when the one they were counted in converts to it, and leaves them be otherwise. */
  function setUnit(unit: Unit | null) {
    form.setData((current) => {
      const from = ratioOf(current.unit);
      const to = ratioOf(unit);

      if (!from || !to || from.dimension !== to.dimension) return { ...current, unit };

      const decimals = current.kind === 'float' ? limits.decimals : 0;
      const counted = (bound: number | null, round: 'up' | 'down') =>
        bound === null ? null : convert(bound, from, to, { precision: limits.decimals, decimals, round });

      return { ...current, unit, min: counted(current.min, 'up'), max: counted(current.max, 'down') };
    });
    form.clearErrors('unit', 'min', 'max');
  }

  function setBounded(bounded: boolean) {
    form.setData((current) => ({
      ...current,
      bounded,
      ...(bounded ? {} : { min: null, max: null, earliest: null, latest: null }),
    }));
    form.clearErrors('min', 'max', 'earliest', 'latest');
  }

  function setOptions(options: OptionRow[]) {
    form.setData('options', options);
    clearErrorsOf('options');
  }

  function setCondition(condition: ConditionForm) {
    form.setData('condition', condition);
    clearErrorsOf('condition');
  }

  /** Clears what the server said of the tab: it names the field of an option or of a rule by its place in the list. */
  function clearErrorsOf(tab: 'options' | 'condition') {
    const stale = Object.keys(errors).filter((field) => tabOf(field) === tab);

    // Without a field to clear, every error would be.
    if (stale.length > 0) form.clearErrors(...(stale as (typeof tab)[]));
  }

  function setOption(index: number, changes: Partial<OptionRow>) {
    setOptions(data.options.map((option, at) => (at === index ? { ...option, ...changes } : option)));
  }

  function swapOptions(index: number, other: number) {
    const options = [...data.options];
    [options[index], options[other]] = [options[other], options[index]];
    setOptions(options);
  }

  function submit(event: FormEvent) {
    event.preventDefault();

    const options = {
      preserveScroll: true,
      onSuccess: onClose,
      // Shows the tab that holds the first field to correct, when there is one.
      onError: (failures: Record<string, string>) => {
        const failed = Object.keys(failures)
          .filter((field) => field !== 'node')
          .map(tabOf);
        const first = tabs.find((tab) => failed.includes(tab));

        if (first) setTab(first);
      },
    };
    const condition = formOf(target.mode === 'edit' ? target.node.condition : undefined);

    form.transform((values) => ({
      kind: values.kind,
      label: values.label,
      description: values.description,
      audience: values.audience,
      required: values.required,
      max_length: values.max_length,
      min: values.min,
      max: values.max,
      unit: values.unit,
      earliest: values.earliest,
      latest: values.latest,
      past: values.past,
      level: values.level,
      options: values.options.map(({ id, label, value }) => ({ ...(id ? { id } : {}), label, value })),
      // A condition that wasn't touched stays as the server has it, which may be written another way.
      ...(isSameCondition(values.condition, condition) ? {} : { condition: conditionOf(values.condition) }),
    }));

    const nodes = `/repositories/${repositoryId}/nodes`;

    if (target.mode === 'add') {
      // Where the node goes, which is not a property of it.
      const place = new URLSearchParams();
      if (target.parent) place.set('parent', target.parent);
      if (target.after) place.set('after', target.after);

      form.post(`${nodes}?${place}`, options);
    } else {
      // The node as it was when its properties were opened, which the server holds a change to.
      form.put(`${nodes}/${target.node.id}?edits=${target.node.edits}`, options);
    }
  }

  const optionsLost = saved && hasOptions(saved) && !hasOptions(type) && (
    <Trans comment="Under the type of a choice field of a form, once another type is picked for it">
      Its options will be removed.
    </Trans>
  );

  const general = (
    <>
      <TextField
        name="label"
        label={t({ comment: 'Label of the field for the label of an element of a form', message: 'Label' })}
        value={data.label}
        onChange={(value) => set('label', value)}
        isRequired
        autoFocus
      />
      <TextField
        name="description"
        label={t({
          comment: 'Label of the field for the text that explains an element of a form to applicants',
          message: 'Description',
        })}
        value={data.description}
        onChange={(value) => set('description', value)}
        multiline
      />
      {type === 'notice' && (
        <Select
          label={t({
            comment: 'Label of the field that says whether a notice of a form explains or warns',
            message: 'Level',
          })}
          selectedKey={data.level}
          onSelectionChange={(key) => set('level', key === 'warning' ? 'warning' : 'info')}
          options={[
            {
              id: 'info',
              name: t({
                comment: 'Level of a notice of a form that explains something',
                message: 'Information',
              }),
            },
            {
              id: 'warning',
              name: t({ comment: 'Level of a notice of a form that warns of something', message: 'Warning' }),
            },
          ]}
        />
      )}
      {hasTypeSettings && (
        <PropertyGroup
          title={
            <Trans comment="Heading in the properties of a field of a form, above the settings for the kind of answer it takes, such as a number with or without decimals">
              Answer
            </Trans>
          }
        >
          {family && families.length > 1 && (
            <Select
              name="kind"
              label={t({ comment: 'Label of the field for the type of an element of a form', message: 'Type' })}
              selectedKey={family.base}
              onSelectionChange={(key) => {
                if (key !== family.base) retype(key as NodeType);
              }}
              options={families.map((option) => ({ id: option.base, name: t(option.name), icon: option.icon }))}
              description={optionsLost}
            />
          )}
          {beforeText && (
            <Switch
              isSelected={isText(type)}
              onChange={(isSelected) => retype(isSelected ? 'text' : beforeText)}
              description={
                <>
                  <Trans comment="Under the switch that turns a field of a form that was already published, such as a number or a date, into a text field">
                    The answers already given are kept as text. Once this is published, it stays a text field.
                  </Trans>{' '}
                  {optionsLost}
                </>
              }
            >
              <Trans comment="Switch in the properties of a field of a form that was already published, such as a number or a date: the field takes any text instead from now on">
                Turn it into a text field
              </Trans>
            </Switch>
          )}
          {family?.variant && (
            <Switch
              isSelected={type === family.variant.type}
              onChange={(isSelected) => retype(isSelected && family.variant ? family.variant.type : family.base)}
              isDisabled={!allows(type === family.base ? family.variant.type : family.base)}
              description={published === family.variant.type && type === family.base && t(family.variant.loss)}
            >
              {t(family.variant.setting)}
            </Switch>
          )}
          {boundsOf(type) === 'number' && (
            <Select
              name="unit"
              label={t({
                comment:
                  'Label of the field for what the answers to a number field of a form are counted in, such as centimetres or hours',
                message: 'Unit',
              })}
              selectedKey={data.unit ?? 'none'}
              onSelectionChange={(key) => setUnit(key === 'none' ? null : (key as Unit))}
              options={unitOptions}
              isDisabled={keptDimension !== undefined && unitOptions.length === 1}
              description={
                keptDimension ? (
                  unitOptions.length === 1 ? (
                    <Trans comment="Under the unit of a number field of a form that was already published, when its unit, such as percent, converts to no other">
                      It was published with this unit, which converts to no other.
                    </Trans>
                  ) : (
                    <Trans comment="Under the unit of a number field of a form that was already published with a unit, such as centimetres: it can only be given another unit of the same kind, such as metres">
                      It was published with a unit, so it only takes one the answers already given convert to.
                    </Trans>
                  )
                ) : (
                  published &&
                  data.unit && (
                    <Trans comment="Under the unit of a number field of a form that was already published without a unit, once one is picked for it">
                      The answers already given will be counted in this unit, as they are.
                    </Trans>
                  )
                )
              }
            />
          )}
        </PropertyGroup>
      )}
      {isField && (
        <PropertyGroup
          title={
            <Trans comment="Heading in the properties of a field of a form, above the settings for what an answer has to respect, such as being given at all or staying within a range">
              Rules
            </Trans>
          }
        >
          <Switch name="required" isSelected={data.required} onChange={(isSelected) => set('required', isSelected)}>
            <Trans comment="Switch in the properties of a field of a form: applicants have to fill the field in">
              Applicants have to fill it in
            </Trans>
          </Switch>
          {isText(type) && (
            <NumberField
              name="max_length"
              label={t({
                comment: 'Label of the field for how many characters a text field of a form takes at most',
                message: 'Maximum length',
              })}
              value={data.max_length}
              onChange={(value) => set('max_length', value)}
              minValue={1}
              formatOptions={withoutDecimals}
            />
          )}
          {boundsOf(type) === 'date' && (
            <Switch
              name="past"
              isSelected={data.past}
              onChange={(isSelected) => {
                set('past', isSelected);
                form.clearErrors('earliest', 'latest');
              }}
            >
              <Trans comment="Switch in the properties of a date field of a form: applicants can only give a date that has already passed, such as a date of birth">
                The date has to be in the past
              </Trans>
            </Switch>
          )}
          {boundsOf(type) === 'date' && (
            <>
              <Switch isSelected={data.bounded} onChange={setBounded}>
                <Trans comment="Switch in the properties of a date field of a form: the date has to lie between an earliest and a latest date">
                  Limit the date to a range
                </Trans>
              </Switch>
              {data.bounded && (
                // A date and a time fits half of the drawer at its full width, not half of a narrow screen.
                <div className={`grid gap-3 ${withTime ? 'sm:grid-cols-2' : 'grid-cols-2'}`}>
                  <DatePicker
                    name="earliest"
                    label={t({
                      comment: 'Label of the field for the earliest date a date field of a form takes',
                      message: 'Earliest',
                    })}
                    value={data.earliest}
                    onChange={(value) => set('earliest', value)}
                    withTime={withTime}
                    maxValue={earlier(data.latest, pastLimit)}
                  />
                  <DatePicker
                    name="latest"
                    label={t({
                      comment: 'Label of the field for the latest date a date field of a form takes',
                      message: 'Latest',
                    })}
                    value={data.latest}
                    onChange={(value) => set('latest', value)}
                    withTime={withTime}
                    minValue={data.earliest}
                    maxValue={pastLimit}
                  />
                </div>
              )}
            </>
          )}
          {boundsOf(type) === 'number' && (
            <>
              <Switch isSelected={data.bounded} onChange={setBounded}>
                <Trans comment="Switch in the properties of a number field of a form: the number has to lie between a minimum and a maximum">
                  Limit the number to a range
                </Trans>
              </Switch>
              {data.bounded && (
                <div className="grid grid-cols-2 gap-3">
                  <NumberField
                    name="min"
                    label={t({
                      comment: 'Label of the field for the smallest number a field of a form takes',
                      message: 'Minimum',
                    })}
                    value={data.min}
                    onChange={(value) => set('min', value)}
                    formatOptions={numberFormat}
                    unit={boundUnit}
                  />
                  <NumberField
                    name="max"
                    label={t({
                      comment: 'Label of the field for the largest number a field of a form takes',
                      message: 'Maximum',
                    })}
                    value={data.max}
                    onChange={(value) => set('max', value)}
                    formatOptions={numberFormat}
                    unit={boundUnit}
                  />
                </div>
              )}
            </>
          )}
        </PropertyGroup>
      )}
      <PropertyGroup
        title={
          <Trans comment="Heading in the properties of an element of a form, above the setting for who gets to see it">
            Visibility
          </Trans>
        }
      >
        <Switch
          name="audience"
          isSelected={data.audience === 'reviewers'}
          onChange={(isSelected) => set('audience', isSelected ? 'reviewers' : 'everyone')}
          isDisabled={target.lock !== null}
          description={
            target.lock === 'parent' ? (
              <Trans comment="Under the switch that keeps an element of a form to reviewers, when it can't be turned off">
                It is inside an element for reviewers only, so it is for them too.
              </Trans>
            ) : target.lock === 'published' ? (
              <Trans comment="Under the switch that keeps an element of a form to reviewers, when it can't be turned off">
                It was published for reviewers only, and can no longer be opened to applicants.
              </Trans>
            ) : (
              <Trans comment="Under the switch that keeps an element of a form to reviewers: what turning it on does">
                Applicants neither see it nor fill it in.
              </Trans>
            )
          }
        >
          <Trans comment="Switch in the properties of an element of a form: only the reviewers of an application see the element, not the applicant">
            For reviewers only
          </Trans>
        </Switch>
      </PropertyGroup>
    </>
  );

  const optionList = (
    <fieldset className="flex flex-col gap-3">
      <legend className="sr-only">
        <Trans comment="Heading above the list of options applicants pick from in a choice field of a form">
          Options
        </Trans>
      </legend>
      {errors.options && <p className="text-sm text-error">{errors.options}</p>}
      {data.options.map((option, index) => {
        const position = index + 1;

        return (
          <div key={option.key} className="flex flex-col gap-2 rounded-box border border-line p-3">
            <div className="grid grid-cols-2 gap-3">
              <TextField
                name={`options.${index}.label`}
                label={t({
                  comment: 'Label of the field for what applicants read for an option of a choice field',
                  message: 'Label',
                })}
                value={option.label}
                onChange={(label) => setOption(index, { label })}
                isRequired
              />
              <TextField
                name={`options.${index}.value`}
                label={t({
                  comment:
                    'Label of the field for what an option of a choice field is known by outside the form, such as a code',
                  message: 'Value',
                })}
                value={option.value}
                onChange={(value) => setOption(index, { value })}
              />
            </div>
            <div className="flex justify-end gap-1">
              <IconButton
                isDisabled={index === 0}
                onPress={() => swapOptions(index, index - 1)}
                label={t({
                  comment:
                    'Accessible name of the button that moves an option of a choice field before the previous one; {position} is its place in the list',
                  message: `Move option ${position} up`,
                })}
              >
                <ArrowUp className="size-4" />
              </IconButton>
              <IconButton
                isDisabled={index === data.options.length - 1}
                onPress={() => swapOptions(index, index + 1)}
                label={t({
                  comment:
                    'Accessible name of the button that moves an option of a choice field after the next one; {position} is its place in the list',
                  message: `Move option ${position} down`,
                })}
              >
                <ArrowDown className="size-4" />
              </IconButton>
              <IconButton
                onPress={() => setOptions(data.options.filter((_, at) => at !== index))}
                label={t({
                  comment:
                    'Accessible name of the button that removes an option of a choice field; {position} is its place in the list',
                  message: `Remove option ${position}`,
                })}
              >
                <Trash2 className="size-4" />
              </IconButton>
            </div>
          </div>
        );
      })}
      <Button
        variant="secondary"
        className="self-start"
        isDisabled={data.options.length >= limits.inline_options}
        onPress={() => setOptions([...data.options, blankOption(nextKey(data.options))])}
      >
        <Trans comment="Button that adds an option to the list applicants pick from in a choice field">
          Add option
        </Trans>
      </Button>
    </fieldset>
  );

  return (
    <FormValidationContext.Provider value={errors}>
      <form onSubmit={submit} className="flex flex-1 flex-col gap-4">
        <p className="flex items-center gap-2 text-sm text-fg-muted">
          <Icon className="size-4" />
          {t(name)}
          {target.mode === 'edit' && <code className="text-xs text-fg-subtle">{target.node.id}</code>}
        </p>
        {errors.node && (
          <p role="alert" className="text-sm text-error">
            {errors.node}
          </p>
        )}

        {hasOptions(type) || isConditional ? (
          <Tabs selectedKey={tab} onSelectionChange={(key) => setTab(String(key))}>
            <TabList
              label={t({
                comment: 'Accessible name of the tabs that split the properties of an element of a form',
                message: 'Properties',
              })}
            >
              <Tab id="general" isInvalid={fields.some((field) => tabOf(field) === 'general')}>
                <Trans comment="Tab of the properties of an element of a form: its label, its description and its settings">
                  General
                </Trans>
              </Tab>
              {hasOptions(type) && (
                <Tab id="options" isInvalid={fields.some((field) => tabOf(field) === 'options')}>
                  <Trans comment="Tab of the options applicants pick from in a choice field of a form">Options</Trans>
                </Tab>
              )}
              {isConditional && (
                <Tab
                  id="condition"
                  isInvalid={hasRuleToComplete || fields.some((field) => tabOf(field) === 'condition')}
                >
                  <Trans comment="Tab of the properties of an element of a form that says when the element is shown: always, or depending on the answers given before it">
                    Condition
                  </Trans>
                </Tab>
              )}
            </TabList>
            <TabPanel id="general">{general}</TabPanel>
            {hasOptions(type) && <TabPanel id="options">{optionList}</TabPanel>}
            {isConditional && (
              <TabPanel id="condition">
                <ConditionEditor
                  value={data.condition}
                  onChange={setCondition}
                  placement={placement}
                  nodes={byId}
                  catalogue={conditions}
                  decimals={limits.decimals}
                  errors={errors}
                />
              </TabPanel>
            )}
          </Tabs>
        ) : (
          general
        )}

        <div className="mt-auto flex justify-end gap-3 pt-4">
          <Button variant="secondary" onPress={onClose}>
            <Trans comment="Button that closes the properties of an element of a form without saving them">
              Cancel
            </Trans>
          </Button>
          <Button type="submit" isPending={form.processing}>
            <Trans comment="Button that saves the properties of an element of a form">Save</Trans>
          </Button>
        </div>
      </form>
    </FormValidationContext.Provider>
  );
}

/** The properties of a node that are about the same thing, under a heading that says what. */
function PropertyGroup({ title, children }: { title: ReactNode; children: ReactNode }) {
  const id = useId();

  return (
    <Group aria-labelledby={id} className="flex flex-col gap-4 border-t border-line pt-4">
      <h4 id={id} className="text-xs font-medium tracking-wide text-fg-subtle uppercase">
        {title}
      </h4>
      {children}
    </Group>
  );
}

/** The tabs of the properties, in their order. */
const tabs = ['general', 'options', 'condition'] as const;

/** The tab a field is in: that of a choice's options, that of the condition, or the general one for any other. */
function tabOf(field: string): (typeof tabs)[number] {
  const [name] = field.split('.');

  return name === 'options' || name === 'condition' ? name : 'general';
}

function initialData(target: DrawerTarget): NodeFormData {
  const node = target.mode === 'edit' ? target.node : null;
  const options = node?.options?.source === 'inline' ? node.options.items : [];
  // A choice needs at least one option, so a new one starts with one to fill in.
  const blank = target.mode === 'add' && hasOptions(target.type) ? [blankOption(0)] : [];

  return {
    kind: target.mode === 'add' ? target.type : target.node.type,
    label: node?.label ?? '',
    description: node?.description ?? '',
    audience: target.lock ? 'reviewers' : (node?.audience ?? 'everyone'),
    required: node?.required ?? false,
    max_length: node?.max_length ?? null,
    bounded: node?.min != null || node?.max != null,
    // A number's bounds are numbers, and a date's are written out.
    min: typeof node?.min === 'number' ? node.min : null,
    max: typeof node?.max === 'number' ? node.max : null,
    // A number that was turned into a text goes back to the unit it was published with.
    unit: node?.unit ?? (target.mode === 'edit' ? target.publishedUnit : null),
    earliest: typeof node?.min === 'string' ? node.min : null,
    latest: typeof node?.max === 'string' ? node.max : null,
    past: node?.past ?? false,
    level: node?.level ?? 'info',
    options: [...options.map(({ id, label, value }, key) => ({ key, id, label, value: value ?? '' })), ...blank],
    condition: formOf(node?.condition),
  };
}

/** What a type takes as bounds, if anything. */
function boundsOf(type: NodeType): 'number' | 'date' | null {
  if (type === 'integer' || type === 'float') return 'number';
  if (type === 'date' || type === 'datetime') return 'date';

  return null;
}

/** Today, or now to the minute, written out in no time zone: the server tells the past by its clock, in UTC. */
function present(withTime: boolean): string {
  return withTime
    ? toCalendarDateTime(now('UTC')).set({ second: 0, millisecond: 0 }).toString()
    : today('UTC').toString();
}

/**
 * The bounds of a date given the other type of date. A date and a time spans the days the date did, as far as now when
 * it has to be in the past, and a date keeps the days the moments were on.
 */
function castDates(current: NodeFormData, kind: NodeType): Partial<NodeFormData> {
  if (current.kind === 'date' && kind === 'datetime') {
    const latest = current.latest && `${current.latest}T23:59:00`;

    return {
      earliest: current.earliest && `${current.earliest}T00:00:00`,
      latest: latest && current.past ? earlier(latest, present(true)) : latest,
    };
  }

  if (current.kind === 'datetime' && kind === 'date') {
    return { earliest: current.earliest?.slice(0, 10) ?? null, latest: current.latest?.slice(0, 10) ?? null };
  }

  return {};
}

/** The earlier of two dates written out the same way, either of which may be missing. */
function earlier(one: string | null, other: string | null): string | null {
  if (one === null || other === null) return one ?? other;

  return one < other ? one : other;
}

function blankOption(key: number): OptionRow {
  return { key, id: null, label: '', value: '' };
}

function nextKey(options: OptionRow[]): number {
  return Math.max(-1, ...options.map((option) => option.key)) + 1;
}
