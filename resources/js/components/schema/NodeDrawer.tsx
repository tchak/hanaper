import { useForm } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { type FormEvent, useEffect, useMemo, useRef, useState } from 'react';
import { FormValidationContext } from 'react-aria-components';

import { Button } from '../Button';
import { Drawer } from '../Drawer';
import { Tab, TabList, TabPanel, Tabs } from '../Tabs';
import { AnswerRules } from './AnswerRules';
import { AnswerSettings } from './AnswerSettings';
import { ConditionEditor } from './ConditionEditor';
import {
  type ConditionCatalogue,
  type ConditionForm,
  isIncomplete,
  isOutOfScope,
  nodesById,
  placementOf,
} from './conditions';
import { GeneralProperties } from './GeneralProperties';
import {
  countedIn,
  type DrawerTarget,
  initialData,
  type NodeFormData,
  type OptionRow,
  type PropertyTab,
  payloadOf,
  retyped,
  staleFields,
  tabOf,
  tabs,
  withBounds,
} from './nodeForm';
import { familyOf, nodeTypes } from './nodeTypes';
import { OptionsEditor } from './OptionsEditor';
import { hasOptions, type NodeType, type SchemaLimits, type SchemaNode } from './types';
import type { Unit, UnitRatio } from './units';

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

function NodeForm({
  repositoryId,
  nodes,
  limits,
  conditions,
  units,
  target,
  onClose,
}: Props & { target: DrawerTarget }) {
  const { t } = useLingui();
  const form = useForm<NodeFormData>(initialData(target));
  const [tab, setTab] = useState<PropertyTab>('general');
  const [isOpening, setOpening] = useState(true);
  const isOpen = useRef(true);
  const { data } = form;
  const type = data.kind;
  const { icon: Icon, name } = nodeTypes[type];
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
  const offered: PropertyTab[] = ['general'];
  if (hasOptions(type)) offered.push('options');
  if (isConditional) offered.push('condition');
  const hasRuleToCorrect =
    data.condition.enabled &&
    data.condition.rows.some((row) => isIncomplete(row, conditions) || isOutOfScope(row, placement));

  useEffect(() => {
    isOpen.current = true;
    setOpening(false);

    return () => {
      isOpen.current = false;
    };
  }, []);

  function set<Field extends keyof NodeFormData>(field: Field, value: NodeFormData[Field]) {
    form.setData((current) => ({ ...current, [field]: value }));
    form.clearErrors(field);
  }

  function retype(kind: NodeType) {
    form.setData((current) => retyped(current, kind));
    form.clearErrors('kind', 'min', 'max', 'earliest', 'latest');
  }

  function setUnit(unit: Unit | null) {
    form.setData((current) => countedIn(current, unit, units, limits));
    form.clearErrors('unit', 'min', 'max');
  }

  function setPast(past: boolean) {
    set('past', past);
    form.clearErrors('earliest', 'latest');
  }

  function setBounded(bounded: boolean) {
    form.setData((current) => withBounds(current, bounded));
    form.clearErrors('min', 'max', 'earliest', 'latest');
  }

  function setOptions(options: OptionRow[], edited?: number) {
    form.setData('options', options);
    clearErrorsOf('options', edited);
  }

  function setCondition(condition: ConditionForm, edited?: number) {
    form.setData('condition', condition);
    clearErrorsOf('condition', edited);
  }

  function clearErrorsOf(list: 'options' | 'condition', edited?: number) {
    const stale = staleFields(fields, list, edited);

    // Without a field to clear, every error would be.
    if (stale.length > 0) form.clearErrors(...(stale as (typeof list)[]));
  }

  function submit(event: FormEvent) {
    event.preventDefault();

    // The button is out of use meanwhile, but Enter still submits a form that has a single text field.
    if (form.processing) return;

    const options = {
      preserveScroll: true,
      // Closed while it was being saved, it may have left its place to the properties of another node.
      onSuccess: () => {
        if (isOpen.current) onClose();
      },
      // Shows the tab that holds the first field to correct, when there is one.
      onError: (failures: Record<string, string>) => {
        const failed = Object.keys(failures)
          .filter((field) => field !== 'node')
          .map(tabOf);
        const first = tabs.find((tab) => failed.includes(tab));

        if (first) setTab(first);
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
              <Tab id="condition" isInvalid={hasRuleToCorrect || fields.some((field) => tabOf(field) === 'condition')}>
                <Trans comment="Tab of the properties of an element of a form that says when the element is shown: always, or depending on the answers given before it">
                  Condition
                </Trans>
              </Tab>
            )}
          </TabList>
          <TabPanel id="general">
            <GeneralProperties data={data} set={set} lock={target.lock} autoFocus={isOpening}>
              <AnswerSettings data={data} target={target} units={units} onRetype={retype} onUnitChange={setUnit} />
              {/* Only what applicants fill in has a family, as opposed to what holds or explains other nodes. */}
              {familyOf(type) && (
                <AnswerRules
                  data={data}
                  set={set}
                  decimals={limits.decimals}
                  onPastChange={setPast}
                  onBoundedChange={setBounded}
                />
              )}
            </GeneralProperties>
          </TabPanel>
          {hasOptions(type) && (
            <TabPanel id="options">
              <OptionsEditor
                value={data.options}
                onChange={setOptions}
                max={limits.inline_options}
                error={errors.options}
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
              />
            </TabPanel>
          )}
        </Tabs>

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
