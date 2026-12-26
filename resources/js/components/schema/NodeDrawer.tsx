import { useForm } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { LoaderCircle } from 'lucide-react';
import { type FormEvent, useEffect, useRef, useState } from 'react';
import {
  DatePickerContext,
  FormValidationContext,
  NumberFieldContext,
  Provider,
  RadioGroupContext,
  SelectContext,
  SwitchFieldContext,
  TextFieldContext,
} from 'react-aria-components';

import { Button } from '../Button';
import { Drawer } from '../Drawer';
import { Tab, TabList, TabPanel, Tabs } from '../Tabs';
import { AnswerRules } from './AnswerRules';
import { AnswerSettings } from './AnswerSettings';
import { ChoiceOptions } from './ChoiceOptions';
import { isSetEditsField, type SetEdits } from './setEdits';
import { ConditionEditor } from './ConditionEditor';
import {
  type ConditionCatalogue,
  type ConditionForm,
  formOf,
  isIncomplete,
  isOutOfScope,
  isSameCondition,
  placementOf,
} from './conditions';
import { GeneralProperties } from './GeneralProperties';
import {
  countedIn,
  type DrawerTarget,
  forAudience,
  initialData,
  type NodeFormData,
  type OptionRow,
  type PropertyTab,
  payloadOf,
  pickableFamilies,
  retyped,
  staleFields,
  tabOf,
  tabs,
  withBounds,
} from './nodeForm';
import { choiceFilling, fillTargets, isFilledByApplicants } from './fills';
import type { StagedImport } from './optionImport';
import { familyOf, nodeTypes } from './nodeTypes';
import { useSchema, useSchemaEditor } from './SchemaEditorContext';
import { hasOptions, type NodeType } from './types';
import type { Unit, UnitRatio } from './units';

interface Props {
  /** What a condition can be. */
  conditions: ConditionCatalogue;
  /** The units a number can be counted in. */
  units: UnitRatio[];
  /** None while the drawer is closed. */
  target: DrawerTarget | null;
  onClose: () => void;
}

/**
 * The drawer that holds the properties of a node of the schema. Nothing is saved until its form is submitted, and it
 * then stays open until the server answers: closed any sooner, it couldn't show what the server refuses.
 */
export function NodeDrawer({ target, onClose, ...props }: Props) {
  const [isSaving, setSaving] = useState(false);

  return (
    <Drawer
      isOpen={target !== null}
      onOpenChange={(isOpen) => !isOpen && !isSaving && onClose()}
      title={
        target?.mode === 'add' && target.type === 'page' ? (
          <Trans comment="Title of the panel where the properties of a new page of a form are filled in">
            New page
          </Trans>
        ) : target?.mode === 'add' ? (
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
      {target && (
        <NodeForm {...props} target={target} onClose={onClose} isSaving={isSaving} onSavingChange={setSaving} />
      )}
    </Drawer>
  );
}

/** The ends of a range, either of which can correct the other. */
const ranges: (keyof NodeFormData)[][] = [
  ['min', 'max'],
  ['earliest', 'latest'],
];

interface FormProps extends Props {
  target: DrawerTarget;
  isSaving: boolean;
  onSavingChange: (isSaving: boolean) => void;
}

function NodeForm({ conditions, units, target, onClose, isSaving, onSavingChange }: FormProps) {
  const { t } = useLingui();
  const { repositoryId, limits, approvesOnSubmission } = useSchemaEditor();
  const { nodes, byId, neverMet } = useSchema();
  const form = useForm<NodeFormData>(initialData(target));
  const [tab, setTab] = useState<PropertyTab>('general');
  const [isOpening, setOpening] = useState(true);
  const element = useRef<HTMLFormElement>(null);
  // How many times the server refused the properties.
  const [refused, setRefused] = useState(0);
  const { data } = form;
  const type = data.kind;
  const { icon: Icon, name } = nodeTypes[type];
  // The server also says, under `node`, what it refuses that no field can correct.
  const errors: Record<string, string> = form.errors;
  // Nor is there a field for the type of a node that can't be given just any.
  const isTypePicked = pickableFamilies(target, type).length > 1;
  const refusals = [errors.node, isTypePicked ? undefined : errors.kind].filter((error) => error !== undefined);
  const fields = Object.keys(errors).filter((field) => field !== 'node');
  const place = target.mode === 'edit' ? { id: target.node.id } : { parent: target.parent, after: target.after };
  const placement = placementOf(nodes, place, data.audience, conditions);
  // Only a node with a field ahead of it to look at can be given a condition, and one that has one keeps it at hand.
  const isConditional = placement.sources.length > 0 || placement.conditioned.length > 0 || data.condition.enabled;
  const offered: PropertyTab[] = ['general'];
  if (hasOptions(type)) offered.push('options');
  if (isConditional) offered.push('condition');
  // It doesn't come back by itself to a tab that is offered again.
  if (!offered.includes(tab)) setTab('general');
  const hasRuleToCorrect =
    data.condition.enabled &&
    data.condition.rows.some((row) => isIncomplete(row, conditions) || isOutOfScope(row, placement.sources));

  // What the server told of the condition holds of the one it has, not of one that is being changed.
  const isConditionSaved = target.mode === 'edit' && isSameCondition(data.condition, formOf(target.node.condition));
  const conditionNeverMet = (target.mode === 'edit' && isConditionSaved && neverMet(target.node)) || null;

  useEffect(() => setOpening(false), []);

  // The first field to correct gets the focus, which tells it, once the tab that holds it is shown.
  useEffect(() => {
    if (refused > 0) element.current?.querySelector<HTMLElement>('[aria-invalid=true]')?.focus();
  }, [refused]);

  /** What is changed while the properties are on their way to the server wouldn't be saved with them. */
  function edit(change: (current: NodeFormData) => NodeFormData) {
    if (!isSaving) form.setData(change);
  }

  function set<Field extends keyof NodeFormData>(field: Field, value: NodeFormData[Field]) {
    edit((current) => ({ ...current, [field]: value }));
    // The two ends of a range that are the wrong way round are told of under the first.
    form.clearErrors(...(ranges.find((ends) => ends.includes(field)) ?? [field]));
  }

  function setAudience(audience: NodeFormData['audience']) {
    edit((current) => forAudience(current, audience, target));
    form.clearErrors('audience', 'required');
  }

  function retype(kind: NodeType) {
    edit((current) => retyped(current, kind));
    form.clearErrors('kind', 'min', 'max', 'earliest', 'latest');
  }

  function setUnit(unit: Unit | null) {
    edit((current) => countedIn(current, unit, units, limits));
    form.clearErrors('unit', 'min', 'max');
  }

  function setPast(past: boolean) {
    set('past', past);
    form.clearErrors('earliest', 'latest');
  }

  function setPositive(positive: boolean) {
    set('positive', positive);
    form.clearErrors('min', 'max');
  }

  function setBounded(bounded: boolean) {
    edit((current) => withBounds(current, bounded));
    form.clearErrors('min', 'max', 'earliest', 'latest');
  }

  function setOptions(options: OptionRow[], edited?: number) {
    edit((current) => ({ ...current, options: options }));
    clearStale(staleFields(fields, 'options', edited));
  }

  function setImport(staged: StagedImport | null) {
    edit((current) => ({ ...current, import: staged }));
    // The options are no longer those the server refused: some were left out, or are back among the others.
    clearStale(['import', ...staleFields(fields, 'options')]);
  }

  function setSetEdits(edits: SetEdits) {
    edit((current) => ({ ...current, set_edits: edits }));
    clearStale(fields.filter(isSetEditsField));
  }

  function setFills(removed: string[], added: string[]) {
    edit((current) => ({ ...current, removed_fills: removed, added_fills: added }));
    // What the options have for a field that is no longer filled in isn't sent.
    clearStale(
      fields.filter((field) => {
        const [name, , , node] = field.split('.');

        return name === 'fills' || (node !== undefined && removed.includes(node)) || isDropped(node);
      }),
    );

    function isDropped(node: string | undefined) {
      return node !== undefined && data.added_fills.includes(node) && !added.includes(node);
    }
  }

  function setCondition(condition: ConditionForm, edited?: number) {
    edit((current) => ({ ...current, condition: condition }));
    clearStale(staleFields(fields, 'condition', edited));
  }

  function clearStale(stale: string[]) {
    // Without a field to clear, every error would be.
    if (stale.length > 0) form.clearErrors(...(stale as (keyof NodeFormData)[]));
  }

  function submit(event: FormEvent) {
    event.preventDefault();

    // The button is out of use meanwhile, but Enter still submits a form that has a single text field.
    if (isSaving) return;

    const options = {
      preserveScroll: true,
      onStart: () => onSavingChange(true),
      onFinish: () => onSavingChange(false),
      onSuccess: onClose,
      // Shows the tab that holds the first field to correct, when there is one.
      onError: (failures: Record<string, string>) => {
        const failed = Object.keys(failures)
          .filter((field) => field !== 'node')
          .map(tabOf);
        const first = tabs.find((tab) => failed.includes(tab));

        if (first) setTab(first);
        setRefused((times) => times + 1);
      },
    };

    form.transform((values) => payloadOf(values, target));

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

  return (
    <Provider
      values={[
        [FormValidationContext, errors],
        [TextFieldContext, { isReadOnly: isSaving }],
        [NumberFieldContext, { isReadOnly: isSaving }],
        [DatePickerContext, { isReadOnly: isSaving }],
        [SwitchFieldContext, { isReadOnly: isSaving }],
        [RadioGroupContext, { isReadOnly: isSaving }],
        [SelectContext, { isDisabled: isSaving }],
      ]}
    >
      <form ref={element} onSubmit={submit} className="flex flex-1 flex-col gap-4">
        <p className="flex items-center gap-2 text-sm text-fg-muted">
          <Icon className="size-4" />
          {t(name)}
          {target.mode === 'edit' && <code className="text-xs text-fg-subtle">{target.node.id}</code>}
        </p>
        {refusals.map((refusal) => (
          <p key={refusal} role="alert" className="text-sm text-error">
            {refusal}
          </p>
        ))}

        {/* A single tab doesn't show, but stays one: its fields would lose the focus if they were put in tabs later. */}
        <Tabs
          selectedKey={offered.includes(tab) ? tab : 'general'}
          onSelectionChange={(key) => setTab(key as PropertyTab)}
        >
          <TabList
            isHidden={offered.length === 1}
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
                isInvalid={
                  hasRuleToCorrect || conditionNeverMet !== null || fields.some((field) => tabOf(field) === 'condition')
                }
              >
                <Trans comment="Tab of the properties of an element of a form that says when the element is shown: always, or depending on the answers given before it">
                  Condition
                </Trans>
              </Tab>
            )}
          </TabList>
          <TabPanel id="general">
            <GeneralProperties
              data={data}
              set={set}
              lock={target.lock}
              onAudienceChange={setAudience}
              autoFocus={isOpening}
            >
              <AnswerSettings data={data} target={target} units={units} onRetype={retype} onUnitChange={setUnit} />
              {/* Only what applicants fill in has a family, as opposed to what holds or explains other nodes. */}
              {familyOf(type) && (
                <AnswerRules
                  data={data}
                  set={set}
                  decimals={limits.decimals}
                  maxTextLength={limits.text_length}
                  approvesOnSubmission={approvesOnSubmission}
                  isFilledByApplicants={
                    target.mode === 'edit' && isFilledByApplicants(byId.values(), target.node.id, type)
                  }
                  filledBy={(target.mode === 'edit' && choiceFilling(byId.values(), target.node.id)?.label) || null}
                  onPastChange={setPast}
                  onPositiveChange={setPositive}
                  onBoundedChange={setBounded}
                />
              )}
            </GeneralProperties>
          </TabPanel>
          {hasOptions(type) && (
            <TabPanel id="options">
              <ChoiceOptions
                data={data}
                target={target}
                onOptionsChange={setOptions}
                onImport={setImport}
                onImportModeChange={(mode) => set('import_mode', mode)}
                onSetEditsChange={setSetEdits}
                onFillsChange={setFills}
                fillTargets={type === 'choice' ? fillTargets(nodes, place, data.audience) : null}
                max={limits.inline_options}
                errors={errors}
              />
            </TabPanel>
          )}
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
                neverMet={conditionNeverMet}
              />
            </TabPanel>
          )}
        </Tabs>

        <div className="mt-auto flex items-center justify-end gap-3 pt-4">
          {/* It is there all along, for assistive technology to tell what comes in it. */}
          <p role="status" className="mr-auto flex items-center gap-2 text-sm text-fg-muted">
            {isSaving && (
              <>
                <LoaderCircle aria-hidden className="size-4 motion-safe:animate-spin" />
                <Trans comment="Shown next to the buttons of the properties of an element of a form while they are being saved">
                  Saving…
                </Trans>
              </>
            )}
          </p>
          <Button variant="secondary" onPress={onClose} isDisabled={isSaving}>
            <Trans comment="Button that closes the properties of an element of a form without saving them">
              Cancel
            </Trans>
          </Button>
          <Button type="submit" isPending={isSaving}>
            <Trans comment="Button that saves the properties of an element of a form">Save</Trans>
          </Button>
        </div>
      </form>
    </Provider>
  );
}
