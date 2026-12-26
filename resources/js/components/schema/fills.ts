import { placeOf, type Source, type Target } from './conditions';
import type { FileColumn } from './optionImport';
import type { NodeType, SchemaNode } from './types';

/** The types of the fields that read what an option has for them as a value of their own. */
const readTypes: NodeType[] = ['text', 'text_long', 'integer', 'float', 'date', 'datetime', 'boolean'];

/** Whether a field of the type reads what an option has for it, which a read-only field has to. */
export function readsCells(type: NodeType): boolean {
  return readTypes.includes(type);
}

/**
 * Whether the options of a choice can fill in a field of the type: one that reads what they have for it, or a choice
 * of a single option, which that names an option of, by its value or else by its label.
 */
export function canBeFilledIn(type: NodeType): boolean {
  return readsCells(type) || type === 'choice';
}

/** A field that can be filled in, with the labels of the nodes that hold it, from the top of the schema. */
export type FillTarget = Source;

/** The fields picked for the columns of a file to fill in, by the place of the column. */
export type PickedFills = Record<number, string>;

/**
 * The fields that picking an option of the choice can fill in, which the server holds it to: those after it that are
 * asked as many times as it is, that no one sees without seeing the choice, and that no other choice fills in.
 */
export function fillTargets(nodes: SchemaNode[], choice: Target, audience: SchemaNode['audience']): FillTarget[] {
  const place = placeOf(nodes, choice);
  if (!place) return [];

  const { entries, end, repetition } = place;
  const taken = new Set(
    entries
      .filter(({ node }) => !('id' in choice) || node.id !== choice.id)
      .flatMap(({ node }) => node.options?.fills ?? [])
      .map((fill) => fill.node),
  );

  return entries
    .slice(end)
    .filter(({ node }) => canBeFilledIn(node.type) && !taken.has(node.id))
    .filter((entry) => entry.repetition === repetition)
    .filter(({ node }) => audience === 'everyone' || node.audience === 'reviewers')
    .map(({ node, ancestors }) => ({ node, path: ancestors.map((ancestor) => ancestor.label) }));
}

/** The fields by what holds them, as in `Your project › Budget`, in the order of the schema. */
export function byPath(targets: FillTarget[]): { path: string; nodes: SchemaNode[] }[] {
  const groups: { path: string; nodes: SchemaNode[] }[] = [];

  for (const { node, path: ancestors } of targets) {
    const path = ancestors.join(' › ');
    const last = groups.at(-1);

    if (last?.path === path) last.nodes.push(node);
    else groups.push({ path, nodes: [node] });
  }

  return groups;
}

/** The choice that fills in the field, if one does. */
export function choiceFilling(nodes: Iterable<SchemaNode>, field: string): SchemaNode | undefined {
  return [...nodes].find(({ options }) => options?.fills?.some((fill) => fill.node === field));
}

/** Whether a choice that applicants pick an option of fills in the field, which is of the type by now. */
export function isFilledByApplicants(nodes: Iterable<SchemaNode>, field: string, type: NodeType): boolean {
  return canBeFilledIn(type) && choiceFilling(nodes, field)?.audience === 'everyone';
}

/** The fields the column can fill in: those that take what it has, and that no other column is picked for. */
export function targetsFor(column: FileColumn, targets: FillTarget[], picked: PickedFills): FillTarget[] {
  const others = Object.entries(picked)
    .filter(([index]) => Number(index) !== column.index)
    .map(([, node]) => node);

  return targets.filter(({ node }) => column.types.includes(node.type) && !others.includes(node.id));
}

/** What is picked, as far as it holds: a column may have become that of the labels, or have no header any more. */
export function heldFills(columns: FileColumn[], targets: FillTarget[], picked: PickedFills): PickedFills {
  return Object.fromEntries(
    columns
      .filter((column) => targetsFor(column, targets, {}).some(({ node }) => node.id === picked[column.index]))
      .map(({ index }) => [index, picked[index]]),
  );
}

/** The fields to fill in as a request that carries a file sends them: see `listedFields`. */
export function fillFields(picked: PickedFills): Record<string, string> {
  return Object.fromEntries(
    Object.entries(picked).flatMap(([column, node], place) => [
      [`fills[${place}][column]`, column],
      [`fills[${place}][node]`, node],
    ]),
  );
}
