import type { ChoiceOption } from './types';

/** What is written of an option: a value left blank is none. */
export interface WrittenOption {
  label: string;
  value: string;
}

/**
 * What a form changes of the options an option set keeps for a choice, one at a time: those it gives another label or
 * another value, by their ids and as the set has them, and those it removes. The set changes once the choice is saved.
 */
export interface SetEdits {
  changed: Record<string, { option: ChoiceOption; written: WrittenOption }>;
  removed: string[];
}

export const noSetEdits: SetEdits = { changed: {}, removed: [] };

/** The option as its fields show it: what was typed, over what the set has. */
export function writtenOf(edits: SetEdits, option: ChoiceOption): WrittenOption {
  return edits.changed[option.id]?.written ?? { label: option.label, value: option.value ?? '' };
}

/** Writes the option another label or another value. One that is written as the set has it is no longer changed. */
export function withOption(edits: SetEdits, option: ChoiceOption, changes: Partial<WrittenOption>): SetEdits {
  const written = { ...writtenOf(edits, option), ...changes };

  if (written.label === option.label && written.value === (option.value ?? '')) {
    const { [option.id]: _same, ...changed } = edits.changed;

    return { ...edits, changed };
  }

  // An option that was changed already keeps its place among the others, which its fields are named after.
  return { ...edits, changed: { ...edits.changed, [option.id]: { option, written } } };
}

/** Removes the option, or keeps it after all. */
export function withRemoved(edits: SetEdits, id: string, isRemoved: boolean): SetEdits {
  const others = edits.removed.filter((removed) => removed !== id);

  return { ...edits, removed: isRemoved ? [...others, id] : others };
}

/** The options that change as the server reads them: one that is removed is not told of otherwise. */
export function changedOptionsOf(edits: SetEdits): (WrittenOption & { id: string })[] {
  return Object.entries(edits.changed)
    .filter(([id]) => !edits.removed.includes(id))
    .map(([id, { written }]) => ({ id, ...written }));
}

/** What the server refuses of an option, and what the option is called. */
export interface OptionRefusal {
  label: string;
  message: string;
}

/**
 * What the server refuses of the options that change, apart from those shown, whose fields tell it: the one to
 * correct may be on another page of the list, or not be what is searched.
 */
export function refusalsOutOfSight(
  edits: SetEdits,
  errors: Record<string, string>,
  shown: ChoiceOption[],
): OptionRefusal[] {
  return changedOptionsOf(edits).flatMap(({ id }, place) =>
    shown.some((option) => option.id === id)
      ? []
      : refusalsAt(`changed_options.${place}`, errors).map((message) => ({
          label: edits.changed[id].option.label,
          message,
        })),
  );
}

/** What the server refuses of the fields under the name, as `options.0` has `options.0.label`. */
export function refusalsAt(name: string, errors: Record<string, string>): string[] {
  return Object.keys(errors)
    .filter((field) => field.startsWith(`${name}.`))
    .map((field) => errors[field]);
}

export function hasSetEdits(edits: SetEdits): boolean {
  return edits.removed.length > 0 || changedOptionsOf(edits).length > 0;
}

/** Whether the field is one of those the server names for what it refuses of the edits. */
export function isSetEditsField(field: string): boolean {
  const [name] = field.split('.');

  return name === 'options' || name === 'changed_options' || name === 'removed_options';
}
