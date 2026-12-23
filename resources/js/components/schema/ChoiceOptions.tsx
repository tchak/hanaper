import { Plural, Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../Button';
import { Radio, RadioGroup } from '../RadioGroup';
import { muted } from '../styles';
import { FilledFields, StagedFields } from './FilledFields';
import type { FillTarget } from './fills';
import { type DrawerTarget, keepsOptionsInSet, type NodeFormData, type OptionRow } from './nodeForm';
import { OptionImportDialog } from './OptionImportDialog';
import { countAfter, countBefore, type ImportMode, isFilledIn, listedOf, type StagedImport } from './optionImport';
import { OptionRefusals } from './OptionRefusals';
import { OptionsEditor } from './OptionsEditor';
import { type OptionRefusal, refusalsAt, type SetEdits } from './setEdits';
import { SetOptionsEditor } from './SetOptionsEditor';
import type { Fill } from './types';

interface Props {
  data: Pick<NodeFormData, 'kind' | 'options' | 'import' | 'import_mode' | 'set_edits' | 'removed_fills'>;
  target: DrawerTarget;
  onOptionsChange: (options: OptionRow[], edited?: number) => void;
  /** Takes the list that was imported for the choice, or none once it is given up. */
  onImport: (staged: StagedImport | null) => void;
  onImportModeChange: (mode: ImportMode) => void;
  onSetEditsChange: (edits: SetEdits) => void;
  onRemovedFillsChange: (removed: string[]) => void;
  /** The fields that picking an option can fill in, for a choice that takes one option. */
  fillTargets: FillTarget[] | null;
  /** How many options a choice lists itself. */
  max: number;
  errors: Record<string, string>;
}

/**
 * The options applicants pick from in a choice: those it lists itself, which are edited one by one, or those an option
 * set keeps, which are too many to list at once. Either way a list can be imported, which the choice takes when it is
 * saved.
 */
export function ChoiceOptions({
  data,
  target,
  onOptionsChange,
  onImport,
  onImportModeChange,
  onSetEditsChange,
  onRemovedFillsChange,
  fillTargets,
  max,
  errors,
}: Props) {
  const set = target.mode === 'edit' ? target.optionSet : null;
  const staged = data.import;
  const fills = target.mode === 'edit' ? fillsOf(target) : [];

  if (staged) {
    return (
      <StagedOptions
        staged={staged}
        mode={data.import_mode}
        onModeChange={onImportModeChange}
        onDiscard={() => onImport(null)}
        // A list that a choice doesn't show any more than it does is no news.
        outgrows={set === null && countAfter(staged, data.import_mode) > max ? max : null}
        isLeavingForm={set === null && staged.fills.length > 0}
        errors={[errors.import, errors.options].filter((error) => error !== undefined)}
        // The options the form lists are sent along, those left blank aside: see `payloadOf`.
        refusals={data.options
          .filter(isFilledIn)
          .flatMap(({ label, value }, place) =>
            refusalsAt(`options.${place}`, errors).map((message) => ({ label: label.trim() || value, message })),
          )}
      />
    );
  }

  return (
    <>
      {set && target.mode === 'edit' ? (
        <div className="flex flex-col gap-4">
          <div className="flex flex-col gap-1">
            <OptionCount count={set.count} first={set.first} />
            <p className={muted}>
              {set.count > max ? (
                <Trans>
                  They are too many to be listed at once, and applicants search them. Search for one to change or remove
                  it, or import a list to change many.
                </Trans>
              ) : (
                <Trans>Search for an option to change or remove it, or import a list to change many.</Trans>
              )}
            </p>
          </div>
          {fills.length > 0 && (
            <FilledFields
              fills={fills}
              removed={data.removed_fills}
              onRemovedChange={onRemovedFillsChange}
              isSingle={data.kind === 'choice'}
            />
          )}
          <SetOptionsEditor
            nodeId={target.node.id}
            edits={data.set_edits}
            onChange={onSetEditsChange}
            errors={errors}
          />
        </div>
      ) : (
        <OptionsEditor value={data.options} onChange={onOptionsChange} max={max} error={errors.options} />
      )}
      <OptionImportDialog
        nodeId={target.mode === 'edit' ? target.node.id : null}
        listed={keepsOptionsInSet(target) ? null : listedOf(data.options)}
        fillTargets={fillTargets}
        onImport={onImport}
      />
    </>
  );
}

interface StagedProps {
  staged: StagedImport;
  mode: ImportMode;
  onModeChange: (mode: ImportMode) => void;
  onDiscard: () => void;
  /** How many options a choice lists itself, when taking the import leaves it with more. */
  outgrows: number | null;
  /** Whether the choice, which lists its options itself, no longer does once they fill in other fields. */
  isLeavingForm: boolean;
  /** What the server refused when the choice was saved: of the import, and of the options as a whole. */
  errors: string[];
  /** What it refused of the options the form lists, which are out of sight until the import is given up. */
  refusals: OptionRefusal[];
}

/** A list that was imported, and what the choice makes of it once it is saved. */
function StagedOptions({
  staged,
  mode,
  onModeChange,
  onDiscard,
  outgrows,
  isLeavingForm,
  errors,
  refusals,
}: StagedProps) {
  const { t } = useLingui();
  const { replace, add } = staged;

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <p className="text-sm font-medium text-fg">
          <Trans comment="Heading above a list of options that was imported for a choice field, which takes them once it is saved">
            Imported list
          </Trans>
        </p>
        <OptionCount count={staged.count} first={staged.first} />
      </div>
      {countBefore(staged) > 0 && (
        <RadioGroup
          value={mode}
          onChange={(value) => onModeChange(value as ImportMode)}
          label={t({
            comment:
              'Label of the choice of what a choice field that has options does with a list of options that was imported for it',
            message: 'What to do with it',
          })}
        >
          <Radio value="replace">
            <span className="flex flex-col">
              <Trans comment="What a choice field does with an imported list of options: its options become those of the list">
                Replace the options
              </Trans>
              <span className="text-fg-muted">
                <Plural
                  value={replace.kept}
                  one="# option stays"
                  other="# options stay"
                  comment="How many options of a choice field are also in the list that replaces them; followed by how many are added and how many are removed"
                />
                {' · '}
                <Plural
                  value={replace.added}
                  one="# is added"
                  other="# are added"
                  comment="How many options an imported list brings to a choice field whose options it replaces; follows how many options stay"
                />
                {' · '}
                <Plural
                  value={replace.removed}
                  one="# is removed"
                  other="# are removed"
                  comment="How many options a choice field loses to the imported list that replaces them; follows how many options stay and how many are added"
                />
              </span>
            </span>
          </Radio>
          <Radio value="add">
            <span className="flex flex-col">
              <Trans comment="What a choice field does with an imported list of options: it keeps its options, and takes those of the list it doesn't have">
                Add to the options
              </Trans>
              <span className="text-fg-muted">
                <Plural
                  value={add.added}
                  one="# option is added"
                  other="# options are added"
                  comment="How many options of an imported list a choice field doesn't have yet, and takes; followed by how many it has already"
                />
                {' · '}
                <Plural
                  value={add.skipped}
                  one="# is there already"
                  other="# are there already"
                  comment="How many options of an imported list a choice field has already, and leaves out; follows how many options are added"
                />
              </span>
            </span>
          </Radio>
        </RadioGroup>
      )}
      {staged.fills.length > 0 && <StagedFields fills={staged.fills} />}
      {outgrows === null && isLeavingForm && (
        <p className={muted}>
          <Trans>
            As the options fill in other fields, they are no longer listed here one by one: search for one to change it,
            or import another list.
          </Trans>
        </p>
      )}
      {outgrows !== null && (
        <p className={muted}>
          <Plural
            value={outgrows}
            one="With more than # option, the list is no longer shown here: applicants search it, and importing another changes it."
            other="With more than # options, the list is no longer shown here: applicants search it, and importing another changes it."
            comment="Shown before a choice field of a form is saved with more options than it lists itself; # is how many it lists"
          />
        </p>
      )}
      {errors.map((error) => (
        <p key={error} role="alert" className="text-sm text-error">
          {error}
        </p>
      ))}
      <OptionRefusals refusals={refusals} />
      {refusals.length > 0 && (
        <p className={muted}>
          <Trans comment="Under what is wrong with the options a choice field already has, while a list that was imported for it is shown in their place">
            The element already has these options. Discard the list to correct them, then import it again.
          </Trans>
        </p>
      )}
      <p className={muted}>
        <Trans>The options are imported once the element is saved.</Trans>
      </p>
      <Button variant="secondary" className="self-start" onPress={onDiscard}>
        <Trans comment="Button that gives up a list of options that was imported for a choice field, before the field is saved">
          Discard the list
        </Trans>
      </Button>
    </div>
  );
}

/** What the choice fills in or, for a node that is no longer one, what it goes back to filling in. */
function fillsOf({ node: { options }, publishedFills }: Extract<DrawerTarget, { mode: 'edit' }>): Fill[] {
  if (!options) return publishedFills;

  return options.source === 'option_set' ? (options.fills ?? []) : [];
}

/** How many options a list has, and the first of them. */
function OptionCount({ count, first }: { count: number; first: string[] }) {
  const names = first.join(', ');

  return (
    <p className="text-sm text-fg">
      <Plural
        value={count}
        one="# option"
        other="# options"
        comment="How many options a list has; followed by a colon and the first of them"
      />
      {': '}
      <span className="text-fg-muted">{count > first.length ? `${names}…` : names}</span>
    </p>
  );
}
