import { getLocalTimeZone, now, toCalendarDateTime, today } from '@internationalized/date';

import { type ConditionForm, conditionOf, formOf, isSameCondition } from './conditions';
import { readsCells } from './fills';
import { familyOf, fieldFamilies, type FieldFamily } from './nodeTypes';
import { type ImportMode, isFilledIn, type OptionSetSummary, type StagedImport } from './optionImport';
import { changedOptionsOf, hasSetEdits, isSetEditsField, noSetEdits, type SetEdits } from './setEdits';
import {
  type AudienceLock,
  type Fill,
  type FillingOption,
  hasOptions,
  isText,
  type NodeType,
  type SchemaLimits,
  type SchemaNode,
} from './types';
import { convert, type Unit, type UnitRatio } from './units';

/**
 * The node whose properties are open: one to add at a place, or one of the schema, with the other types it can be
 * given, and the type, the unit and the options it was published with, if it was. Its option set is the one that
 * keeps its options when it lists none itself: its own or, for one that is no longer a choice, the one it was
 * published with. Its lock says whether it has to be for the reviewers only.
 */
export type DrawerTarget = { lock: AudienceLock | null } & (
  | { mode: 'add'; type: NodeType; parent: string | null; after: string | null }
  | {
      mode: 'edit';
      node: SchemaNode;
      retypes: NodeType[];
      published: NodeType | null;
      publishedUnit: Unit | null;
      publishedOptions: FillingOption[];
      publishedFills: Fill[];
      optionSet: OptionSetSummary | null;
    }
);

export interface OptionRow {
  /** Tells the rows apart while they are edited: a new option has no id yet. */
  key: number;
  id: string | null;
  label: string;
  value: string;
  /** What it fills in other fields with: see `FillingOption`. */
  cells: Record<string, string>;
}

/** The bounds of a number, and what they are counted in. */
type Bounds = Pick<NodeFormData, 'unit' | 'min' | 'max'>;

/** The properties of a node as they are edited. */
export interface NodeFormData {
  kind: NodeType;
  label: string;
  description: string;
  audience: SchemaNode['audience'];
  /** Whether only a choice fills the field in, for as long as it can be: see `isReadOnly`. */
  read_only: boolean;
  required: boolean;
  max_length: number | null;
  /** Whether the number or the date has bounds. Turned off, they are emptied. */
  bounded: boolean;
  min: number | null;
  max: number | null;
  positive: boolean;
  /** What a number and its bounds are counted in, if anything. */
  unit: Unit | null;
  /** What the bounds were before another unit or another type rounded them, which going back to it gives again. */
  rounded: { from: Bounds; to: Bounds } | null;
  /** The bounds of a date, written out: `2024-05-10`, or `2024-05-10T14:30:00` with a time. */
  earliest: string | null;
  latest: string | null;
  past: boolean;
  level: 'info' | 'warning';
  options: OptionRow[];
  /** The list of options that was imported for the choice to take, and how it takes it. */
  import: StagedImport | null;
  import_mode: ImportMode;
  /** What changes of the options an option set keeps for the choice. */
  set_edits: SetEdits;
  /** The fields that picking an option of the choice no longer fills in. */
  removed_fills: string[];
  /** Those that it fills in besides, for a choice that lists its options. */
  added_fills: string[];
  condition: ConditionForm;
}

/** Gives a property another value. */
export type SetProperty = <Field extends keyof NodeFormData>(field: Field, value: NodeFormData[Field]) => void;

/** The tabs of the properties, in their order. */
export const tabs = ['general', 'options', 'condition'] as const;

export type PropertyTab = (typeof tabs)[number];

/** The tab a field is in: that of a choice's options, that of the condition, or the general one for any other. */
export function tabOf(field: string): PropertyTab {
  const [name] = field.split('.');

  if (name === 'import' || name === 'fills' || isSetEditsField(field)) return 'options';

  return name === 'condition' ? name : 'general';
}

/**
 * The fields among these that an edit to a list, the options or the rules of the condition, has the last word on. The
 * server names those of an item by its place: they are the ones of the item that was edited, or all of them once
 * items came, went or moved.
 */
export function staleFields(fields: string[], list: 'options' | 'condition', edited?: number): string[] {
  return fields.filter((field) => {
    const [name, place] = field.split('.');

    return name === list && (edited === undefined || place === undefined || Number(place) === edited);
  });
}

export function initialData(target: DrawerTarget): NodeFormData {
  const node = target.mode === 'edit' ? target.node : null;
  // A choice that was turned into a text goes back to the options it was published with.
  const former = target.mode === 'edit' && !node?.options ? target.publishedOptions : [];
  const options = node?.options?.source === 'inline' ? node.options.items : former;
  // A choice needs at least one option, so a new one starts with one to fill in.
  const blank = target.mode === 'add' && hasOptions(target.type) ? [blankOption(0)] : [];
  const kind = target.mode === 'add' ? target.type : target.node.type;
  const audience = target.lock ? 'reviewers' : (node?.audience ?? 'everyone');

  return {
    kind,
    label: node?.label ?? '',
    description: node?.description ?? '',
    audience,
    read_only: node?.read_only ?? false,
    required: node?.required ?? isRequiredByDefault(kind, audience),
    max_length: node?.max_length ?? null,
    bounded: node?.min != null || node?.max != null,
    // A number's bounds are numbers, and a date's are written out.
    min: typeof node?.min === 'number' ? node.min : null,
    max: typeof node?.max === 'number' ? node.max : null,
    positive: node?.positive ?? false,
    // A number that was turned into a text goes back to the unit it was published with.
    unit: node?.unit ?? (target.mode === 'edit' ? target.publishedUnit : null),
    rounded: null,
    earliest: typeof node?.min === 'string' ? node.min : null,
    latest: typeof node?.max === 'string' ? node.max : null,
    past: node?.past ?? false,
    level: node?.level ?? 'info',
    options: [
      ...options.map(({ id, label, value, cells }, key) => ({
        key,
        id,
        label,
        value: value ?? '',
        cells: cells ?? {},
      })),
      ...blank,
    ],
    import: null,
    import_mode: 'replace',
    set_edits: noSetEdits,
    removed_fills: [],
    added_fills: [],
    condition: formOf(node?.condition),
  };
}

/**
 * Whether a new field starts required: one the applicants fill in does, but not a switch, which would then have to be
 * turned on.
 */
function isRequiredByDefault(kind: NodeType, audience: SchemaNode['audience']): boolean {
  return audience === 'everyone' && kind !== 'boolean';
}

/** The properties once the node is for the audience: a new field is required as fields for it are by default. */
export function forAudience(current: NodeFormData, audience: SchemaNode['audience'], target: DrawerTarget) {
  const required = target.mode === 'add' ? isRequiredByDefault(current.kind, audience) : current.required;

  return { ...current, audience, required };
}

/** Whether the field can be read-only: one for everyone, of a type that reads what the option of a choice has for it. */
export function canBeReadOnly({ kind, audience }: Pick<NodeFormData, 'kind' | 'audience'>): boolean {
  return audience === 'everyone' && readsCells(kind);
}

/** Whether the field is read-only. One that no longer can be keeps the setting in case it can again. */
export function isReadOnly(data: Pick<NodeFormData, 'kind' | 'audience' | 'read_only'>): boolean {
  return data.read_only && canBeReadOnly(data);
}

/** What is asked of the answer to a field, where nothing is. */
const noRules = {
  required: false,
  max_length: null,
  min: null,
  max: null,
  positive: false,
  earliest: null,
  latest: null,
  past: false,
} satisfies Partial<NodeFormData>;

/** The properties as the server reads them. */
export function payloadOf(data: NodeFormData, target: DrawerTarget) {
  const {
    bounded: _bounded,
    rounded: _rounded,
    options,
    import: staged,
    import_mode,
    set_edits,
    removed_fills,
    added_fills: _added,
    condition,
    ...properties
  } = data;
  const saved = formOf(target.mode === 'edit' ? target.node.condition : undefined);
  const isChoice = hasOptions(properties.kind);
  // The rows that were left blank give way to an import, which is told apart from the others only.
  const rows = staged ? options.filter(isFilledIn) : options;
  const fills = filledFields(data, target);

  return {
    ...properties,
    // The rules a read-only field had are kept in the form in case it is one to fill in again.
    ...(isReadOnly(data) ? noRules : {}),
    read_only: isReadOnly(data),
    // Those a field had as a choice are kept in case it is one again, and the server would check them all the same.
    // A choice whose options an option set keeps lists none: left out, it goes on with its set.
    ...(isChoice && !keepsOptionsInSet(target)
      ? {
          options: rows.map(({ id, label, value, cells }) => ({
            ...(id ? { id } : {}),
            label,
            value,
            ...(fills.length > 0 ? { cells } : {}),
          })),
          ...(fills.length > 0 ? { fills } : {}),
        }
      : {}),
    ...(isChoice && staged ? { import: staged.id, import_mode } : {}),
    // An import has the last word on the options: what was changed of them one at a time waits for it to be given up.
    ...(isChoice && !staged && keepsOptionsInSet(target) && hasSetEdits(set_edits)
      ? { changed_options: changedOptionsOf(set_edits), removed_options: set_edits.removed }
      : {}),
    ...(isChoice && !staged && keepsOptionsInSet(target) && removed_fills.length > 0 ? { removed_fills } : {}),
    // A condition that wasn't touched stays as the server has it, which may be written another way.
    ...(isSameCondition(condition, saved) ? {} : { condition: conditionOf(condition) }),
  };
}

/** What the choice fills in or, for a node that is no longer one, what it goes back to filling in. */
export function fillsOf(target: DrawerTarget): Fill[] {
  if (target.mode === 'add') return [];

  return target.node.options ? (target.node.options.fills ?? []) : target.publishedFills;
}

/** The fields that picking an option fills in once the choice is saved, by their ids. */
export function filledFields(
  { kind, removed_fills, added_fills }: Pick<NodeFormData, 'kind' | 'removed_fills' | 'added_fills'>,
  target: DrawerTarget,
): string[] {
  if (kind !== 'choice') return [];

  const kept = fillsOf(target).filter(({ node }) => !removed_fills.includes(node));

  return [...kept.map(({ node }) => node), ...added_fills];
}

/** Whether an option set keeps the options of the node, which then lists none itself. */
export function keepsOptionsInSet(target: DrawerTarget): boolean {
  return target.mode === 'edit' && target.optionSet !== null;
}

/** Whether the node can be given the type: any for a new one, and what the server allows another. */
export function allows(target: DrawerTarget, kind: NodeType): boolean {
  return target.mode === 'add' || kind === target.node.type || target.retypes.includes(kind);
}

/**
 * The families of fields the node can be picked one of: any for a field that was never published, and none for
 * another. A new node was given its own from the menu that added it.
 */
export function pickableFamilies(target: DrawerTarget, kind: NodeType): FieldFamily[] {
  if (target.mode === 'add' || target.published) return [];

  return fieldFamilies.filter((family) => family === familyOf(kind) || allows(target, family.base));
}

/**
 * The type a published field goes back to when it is turned into a text and back, which is all it can become until
 * that is published: the type it has or, once it was saved as a text, the one it was published with. None for a field
 * that can't be turned into a text, or was published as one.
 */
export function typeBeforeText(target: DrawerTarget): NodeType | null {
  if (target.mode === 'add' || !target.published || isText(target.published) || !allows(target, 'text')) return null;

  return isText(target.node.type) ? target.published : target.node.type;
}

/**
 * The units a number can be given. One that was published with a unit keeps one of its dimension, which the answers it
 * was given convert to, and any other number can go without a unit.
 */
export function pickableUnits(target: DrawerTarget, units: UnitRatio[]): { units: UnitRatio[]; isOptional: boolean } {
  const published = ratioOf(units, target.mode === 'edit' ? target.publishedUnit : null);

  return published
    ? { units: units.filter(({ dimension }) => dimension === published.dimension), isOptional: false }
    : { units, isOptional: true };
}

/** The bounds of the number before they were rounded, unless they were changed since. */
function boundsBefore({ unit, min, max, rounded }: NodeFormData): Bounds {
  const isAsRounded = rounded?.to.unit === unit && rounded.to.min === min && rounded.to.max === max;

  return isAsRounded ? rounded.from : { unit, min, max };
}

/** The bounds of the number as its type writes them: with decimals, they are again what they were before. */
function castBounds(current: NodeFormData, kind: NodeType): Partial<NodeFormData> {
  const from = boundsBefore(current);

  if (kind === 'float') return from.unit === current.unit ? from : {};
  if (kind !== 'integer') return {};

  // An integer keeps within the bounds the decimal number had, even when it was of another type in between.
  const to = {
    unit: current.unit,
    min: current.min === null ? null : Math.ceil(current.min),
    max: current.max === null ? null : Math.floor(current.max),
  };

  return { ...to, rounded: { from, to } };
}

/** The properties once the node is given another type. */
export function retyped(current: NodeFormData, kind: NodeType): NodeFormData {
  const next = {
    ...current,
    kind,
    ...castBounds(current, kind),
    ...castDates(current, kind),
    // A choice needs at least one option.
    options: hasOptions(kind) && current.options.length === 0 ? [blankOption(0)] : current.options,
  };
  const bounds = boundsOf(kind) === 'number' ? [next.min, next.max] : [next.earliest, next.latest];
  // A range that is being filled in stays open while the type keeps to numbers, or to dates.
  const staysOpen = current.bounded && boundsOf(kind) === boundsOf(current.kind);

  return { ...next, bounded: staysOpen || bounds.some((bound) => bound !== null) };
}

/**
 * The properties once the number is counted in the unit: so are its bounds when the one they were counted in converts
 * to it, and they are left as they are otherwise.
 */
export function countedIn(
  current: NodeFormData,
  unit: Unit | null,
  units: UnitRatio[],
  limits: Pick<SchemaLimits, 'decimals'>,
): NodeFormData {
  const before = boundsBefore(current);
  const from = ratioOf(units, before.unit);
  const to = ratioOf(units, unit);

  if (!from || !to || from.dimension !== to.dimension) return { ...current, unit };

  const decimals = current.kind === 'float' ? limits.decimals : 0;
  const counted = (bound: number | null, round: 'up' | 'down') =>
    bound === null ? null : convert(bound, from, to, { precision: limits.decimals, decimals, round });

  const bounds = { unit, min: counted(before.min, 'up'), max: counted(before.max, 'down') };

  return { ...current, ...bounds, rounded: { from: before, to: bounds } };
}

export function ratioOf(units: UnitRatio[], unit: Unit | null): UnitRatio | undefined {
  return units.find((ratio) => ratio.unit === unit);
}

/** The properties once the number or the date has bounds, or has none any more. */
export function withBounds(current: NodeFormData, bounded: boolean): NodeFormData {
  return {
    ...current,
    bounded,
    ...(bounded ? {} : { min: null, max: null, earliest: null, latest: null }),
  };
}

/** What a type takes as bounds, if anything. */
export function boundsOf(type: NodeType): 'number' | 'date' | null {
  if (type === 'integer' || type === 'float') return 'number';
  if (type === 'date' || type === 'datetime') return 'date';

  return null;
}

/** Today, or now to the minute, written out in no time zone: as it is where the user is, which the server allows. */
export function present(withTime: boolean): string {
  return withTime
    ? toCalendarDateTime(now(getLocalTimeZone())).set({ second: 0, millisecond: 0 }).toString()
    : today(getLocalTimeZone()).toString();
}

/**
 * The bounds of a date as the type of date writes them. A date and a time spans the days the date did, as far as now
 * when it has to be in the past, and a date keeps the days the moments were on. It goes by how the bounds are written
 * rather than by the type they come from: another type keeps them as they are, until one of a date is back.
 */
function castDates({ earliest, latest, past }: NodeFormData, kind: NodeType): Partial<NodeFormData> {
  if (kind === 'datetime') {
    const end = withTimeOfDay(latest, '23:59:00');

    return {
      earliest: withTimeOfDay(earliest, '00:00:00'),
      latest: end !== latest && past ? earlier(end, present(true)) : end,
    };
  }

  if (kind === 'date') {
    return { earliest: earliest?.slice(0, 10) ?? null, latest: latest?.slice(0, 10) ?? null };
  }

  return {};
}

/** The date written out with the time, unless it has one already. */
function withTimeOfDay(date: string | null, time: string): string | null {
  return date === null || date.includes('T') ? date : `${date}T${time}`;
}

/** The earlier of two dates written out the same way, either of which may be missing. */
export function earlier(one: string | null, other: string | null): string | null {
  if (one === null || other === null) return one ?? other;

  return one < other ? one : other;
}

export function blankOption(key: number): OptionRow {
  return { key, id: null, label: '', value: '', cells: {} };
}

/** A key that tells a new row, an option or a rule, from those there are. */
export function nextKey(rows: { key: number }[]): number {
  return Math.max(-1, ...rows.map((row) => row.key)) + 1;
}
