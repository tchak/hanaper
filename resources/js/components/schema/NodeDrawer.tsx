import { useForm } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { ArrowDown, ArrowUp, Trash2 } from 'lucide-react';
import { type FormEvent, useState } from 'react';
import { FormValidationContext } from 'react-aria-components';

import { Button } from '../Button';
import { Drawer } from '../Drawer';
import { IconButton } from '../IconButton';
import { NumberField } from '../NumberField';
import { Select } from '../Select';
import { Switch } from '../Switch';
import { Tab, TabList, TabPanel, Tabs } from '../Tabs';
import { TextField } from '../TextField';
import { nodeTypes } from './nodeTypes';
import type { AudienceLock, NodeType, SchemaLimits, SchemaNode } from './types';

/**
 * The node whose properties are open: one to add at a place, or one of the schema, with the other types it can be
 * given. Its lock says whether it has to be for the reviewers only.
 */
export type DrawerTarget = { lock: AudienceLock | null } & (
  | { mode: 'add'; type: NodeType; parent: string | null; after: string | null }
  | { mode: 'edit'; node: SchemaNode; retypes: NodeType[] }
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
  /** Whether the number has bounds: without, neither is sent. */
  bounded: boolean;
  min: number | null;
  max: number | null;
  past: boolean;
  level: 'info' | 'warning';
  options: OptionRow[];
}

interface Props {
  repositoryId: string;
  limits: SchemaLimits;
  /** None while the drawer is closed. */
  target: DrawerTarget | null;
  onClose: () => void;
}

/** The drawer that holds the properties of a node. Nothing is saved until its form is submitted. */
export function NodeDrawer({ repositoryId, limits, target, onClose }: Props) {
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
      {target && <NodeForm repositoryId={repositoryId} limits={limits} target={target} onClose={onClose} />}
    </Drawer>
  );
}

const withoutDecimals = { maximumFractionDigits: 0 };

/** The types of fields, which are the only ones a node can be given instead of its own, in the order they are offered. */
const fieldTypes: NodeType[] = ['text', 'integer', 'float', 'date', 'boolean', 'choice'];

function NodeForm({ repositoryId, limits, target, onClose }: Props & { target: DrawerTarget }) {
  const { t } = useLingui();
  const form = useForm<NodeFormData>(initialData(target));
  const [tab, setTab] = useState('general');
  const { data } = form;
  const type = data.kind;
  const { icon: Icon, name } = nodeTypes[type];
  // The type the node has in the schema, and those it can be given instead.
  const saved = target.mode === 'edit' ? target.node.type : null;
  const retypes = target.mode === 'edit' ? target.retypes : [];

  // What applicants fill in, as opposed to what holds or explains other nodes.
  const isField = !['section', 'repetition', 'notice'].includes(type);
  const numberFormat = type === 'float' ? { maximumFractionDigits: limits.decimals } : withoutDecimals;
  // The server also says, under `node`, what it refuses that no field can correct.
  const errors: Record<string, string> = form.errors;
  const fields = Object.keys(errors).filter((field) => field !== 'node');

  function set<Field extends keyof NodeFormData>(field: Field, value: NodeFormData[Field]) {
    form.setData((current) => ({ ...current, [field]: value }));
    form.clearErrors(field);
  }

  function retype(kind: NodeType) {
    form.setData((current) => ({
      ...current,
      kind,
      // An integer keeps within the bounds the decimal number had.
      ...(current.kind === 'float' && kind === 'integer'
        ? {
            min: current.min === null ? null : Math.ceil(current.min),
            max: current.max === null ? null : Math.floor(current.max),
          }
        : {}),
      // A choice needs at least one option.
      options: kind === 'choice' && current.options.length === 0 ? [blankOption(0)] : current.options,
    }));
    form.clearErrors('kind', 'min', 'max');
  }

  function setBounded(bounded: boolean) {
    form.setData((current) => ({ ...current, bounded, ...(bounded ? {} : { min: null, max: null }) }));
    form.clearErrors('min', 'max');
  }

  function setOptions(options: OptionRow[]) {
    form.setData('options', options);
    // Only what the server said of the options: it names the field of one by its place in the list.
    const stale = Object.keys(errors).filter((field) => field === 'options' || field.startsWith('options.'));

    // Without a field to clear, every error would be.
    if (stale.length > 0) form.clearErrors(...(stale as 'options'[]));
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
        const fields = Object.keys(failures).filter((field) => field !== 'node');

        if (fields.some((field) => !isOption(field))) setTab('general');
        else if (fields.length > 0) setTab('options');
      },
    };

    form.transform((values) => ({
      kind: values.kind,
      label: values.label,
      description: values.description,
      audience: values.audience,
      required: values.required,
      max_length: values.max_length,
      min: values.min,
      max: values.max,
      past: values.past,
      level: values.level,
      options: values.options.map(({ id, label, value }) => ({ ...(id ? { id } : {}), label, value })),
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
      {saved && retypes.length > 0 && (
        <Select
          name="kind"
          label={t({ comment: 'Label of the field for the type of an element of a form', message: 'Type' })}
          selectedKey={type}
          onSelectionChange={(key) => retype(key as NodeType)}
          options={fieldTypes
            .filter((option) => option === saved || retypes.includes(option))
            .map((option) => ({ id: option, name: t(nodeTypes[option].name) }))}
          description={
            saved === 'choice' &&
            type !== 'choice' && (
              <Trans comment="Under the type of a choice field of a form, once another type is picked for it">
                Its options will be removed.
              </Trans>
            )
          }
        />
      )}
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
      {type === 'text' && (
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
      {isField && (
        <Switch name="required" isSelected={data.required} onChange={(isSelected) => set('required', isSelected)}>
          <Trans comment="Switch in the properties of a field of a form: applicants have to fill the field in">
            Applicants have to fill it in
          </Trans>
        </Switch>
      )}
      {type === 'date' && (
        <Switch name="past" isSelected={data.past} onChange={(isSelected) => set('past', isSelected)}>
          <Trans comment="Switch in the properties of a date field of a form: applicants can only give a date that has already passed, such as a date of birth">
            The date has to be in the past
          </Trans>
        </Switch>
      )}
      {(type === 'integer' || type === 'float') && (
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
              />
            </div>
          )}
        </>
      )}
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

        {type === 'choice' ? (
          <Tabs selectedKey={tab} onSelectionChange={(key) => setTab(String(key))}>
            <TabList
              label={t({
                comment: 'Accessible name of the tabs that split the properties of an element of a form',
                message: 'Properties',
              })}
            >
              <Tab id="general" isInvalid={fields.some((field) => !isOption(field))}>
                <Trans comment="Tab of the properties of an element of a form: its label, its description and its settings">
                  General
                </Trans>
              </Tab>
              <Tab id="options" isInvalid={fields.some(isOption)}>
                <Trans comment="Tab of the options applicants pick from in a choice field of a form">Options</Trans>
              </Tab>
            </TabList>
            <TabPanel id="general">{general}</TabPanel>
            <TabPanel id="options">{optionList}</TabPanel>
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

/** Whether the field is in the tab of a choice's options. Any other field is in the general tab. */
function isOption(field: string): boolean {
  return field === 'options' || field.startsWith('options.');
}

function initialData(target: DrawerTarget): NodeFormData {
  const node = target.mode === 'edit' ? target.node : null;
  const options = node?.options?.source === 'inline' ? node.options.items : [];
  // A choice needs at least one option, so a new one starts with one to fill in.
  const blank = target.mode === 'add' && target.type === 'choice' ? [blankOption(0)] : [];

  return {
    kind: target.mode === 'add' ? target.type : target.node.type,
    label: node?.label ?? '',
    description: node?.description ?? '',
    audience: target.lock ? 'reviewers' : (node?.audience ?? 'everyone'),
    required: node?.required ?? false,
    max_length: node?.max_length ?? null,
    bounded: node?.min != null || node?.max != null,
    min: node?.min ?? null,
    max: node?.max ?? null,
    past: node?.past ?? false,
    level: node?.level ?? 'info',
    options: [...options.map(({ id, label, value }, key) => ({ key, id, label, value: value ?? '' })), ...blank],
  };
}

function blankOption(key: number): OptionRow {
  return { key, id: null, label: '', value: '' };
}

function nextKey(options: OptionRow[]): number {
  return Math.max(-1, ...options.map((option) => option.key)) + 1;
}
