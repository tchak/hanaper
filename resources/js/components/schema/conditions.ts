import type { Condition, ConditionRule, ConditionValue, Contradiction, NodeType, Operator, SchemaNode } from './types';

/** What the conditions of a schema can be, as the server tells it: it is the one that holds them to it. */
export interface ConditionCatalogue {
  /** The types of the fields a rule can look at, each with the operators its answers take. */
  fields: { type: NodeType; value_type: ValueType; operators: Operator[] }[];
  /** How many values each operator takes. */
  operators: { operator: Operator; min_values: number; max_values: number }[];
  /** How many rules a condition holds. */
  max_rules: number;
}

/** What the answers to a field are, as far as conditions go. */
export type ValueType = 'text' | 'number' | 'boolean' | 'choice' | 'choices' | 'date' | 'datetime';

/** A field a rule can look at, with the labels of the nodes that hold it, from the top of the schema. */
export interface Source {
  node: SchemaNode;
  path: string[];
}

/** Where a node is, as far as its condition goes. */
export interface Placement {
  /** The fields its rules can look at, in the order of the schema. */
  sources: Source[];
  /** The nodes that hold it and are shown under a condition, which it is then shown under too, outermost first. */
  conditioned: SchemaNode[];
}

/** The node whose condition is edited: one of the schema, or one to add first in `parent` or right after `after`. */
export type Target = { id: string } | { parent: string | null; after: string | null };

interface Entry {
  node: SchemaNode;
  ancestors: SchemaNode[];
  /** The repetition it is in, if any. */
  repetition: string | null;
  /** How many nodes come before the end of what it holds. */
  end: number;
}

/** The nodes in the order of the schema: each ahead of what it holds. */
function entries(
  nodes: SchemaNode[],
  ancestors: SchemaNode[] = [],
  repetition: string | null = null,
  all: Entry[] = [],
): Entry[] {
  for (const node of nodes) {
    const entry = { node, ancestors, repetition, end: 0 };

    all.push(entry);
    entries(node.children, [...ancestors, node], node.type === 'repetition' ? node.id : repetition, all);
    entry.end = all.length;
  }

  return all;
}

/**
 * Where the target is among the nodes of the schema: how many of them are before it, how many are before what follows
 * it, what holds it, and the repetition it is in, if any. None for a node the schema doesn't have.
 */
export function placeOf(nodes: SchemaNode[], target: Target) {
  const all = entries(nodes);
  const at = (id: string | null) => all.findIndex((entry) => entry.node.id === id);
  let before: number;
  let end: number;
  let ancestors: SchemaNode[];

  if ('id' in target) {
    before = at(target.id);
    if (before < 0) return null;

    end = all[before].end;
    ancestors = all[before].ancestors;
  } else {
    const parent = all[at(target.parent)];
    const after = all[at(target.after)];

    before = after ? after.end : parent ? at(target.parent) + 1 : 0;
    end = before;
    ancestors = parent ? [...parent.ancestors, parent.node] : [];
  }

  const repetition = ancestors.find((ancestor) => ancestor.type === 'repetition')?.id ?? null;

  return { entries: all, before, end, ancestors, repetition };
}

/**
 * What the rules of the target can look at, which the server holds them to: the fields ahead of it that are asked
 * once, or in the repetition it is in, and that those who see it see too.
 */
export function placementOf(
  nodes: SchemaNode[],
  target: Target,
  audience: SchemaNode['audience'],
  catalogue: ConditionCatalogue,
): Placement {
  const place = placeOf(nodes, target);
  if (!place) return { sources: [], conditioned: [] };

  const { entries, before, ancestors, repetition } = place;
  const sources = entries
    .slice(0, before)
    .filter(({ node }) => catalogue.fields.some((field) => field.type === node.type))
    .filter((source) => source.repetition === null || source.repetition === repetition)
    .filter(({ node }) => audience === 'reviewers' || node.audience === 'everyone')
    .map(asSource);

  return { sources, conditioned: ancestors.filter((ancestor) => ancestor.condition) };
}

/** Those of the fields that a condition can look at when it is no node's, as the server tells them by their ids. */
export function sourcesAmong(nodes: SchemaNode[], ids: string[]): Source[] {
  return entries(nodes)
    .filter(({ node }) => ids.includes(node.id))
    .map(asSource);
}

function asSource({ node, ancestors }: Entry): Source {
  return { node, path: ancestors.map((ancestor) => ancestor.label) };
}

/** A rule as it is edited. */
export interface RuleRow {
  /** Tells the rows apart while they are edited. */
  key: number;
  /** The id of the field it looks at. */
  source: string | null;
  operator: Operator | null;
  values: ConditionValue[];
}

/** A condition as it is edited: whether the node has one, and its rules, which all have to hold or any of which does. */
export interface ConditionForm {
  enabled: boolean;
  combinator: 'and' | 'or';
  rows: RuleRow[];
}

export function blankRow(key: number): RuleRow {
  return { key, source: null, operator: null, values: [] };
}

function isRule(condition: Condition): condition is ConditionRule {
  return condition[0] !== 'and' && condition[0] !== 'or';
}

/** The rules of a condition, and what joins them: a rule on its own is joined to nothing. */
export function rulesOf(condition: Condition): { combinator: 'and' | 'or'; rules: ConditionRule[] } {
  if (isRule(condition)) return { combinator: 'and', rules: [condition] };

  const [combinator, ...operands] = condition;

  return { combinator, rules: operands.filter(isRule) };
}

/** The id of the field a rule looks at, which it names as `node:<id>`. */
export function sourceOf([, source]: ConditionRule): string | null {
  return source?.startsWith('node:') ? source.slice('node:'.length) : null;
}

export function formOf(condition: Condition | undefined): ConditionForm {
  if (!condition) return { enabled: false, combinator: 'and', rows: [] };

  const { combinator, rules } = rulesOf(condition);
  const rows = rules.map((rule, key) => {
    const [operator, , ...values] = rule;

    return { key, source: sourceOf(rule), operator, values };
  });

  return { enabled: true, combinator, rows };
}

/** The condition as the server reads it. A rule that lacks its operator has no values to go with it. */
export function conditionOf({ enabled, combinator, rows }: ConditionForm): Condition | null {
  if (!enabled || rows.length === 0) return null;

  const rules = rows.map(({ source, operator, values }): ConditionRule => [
    operator,
    source === null ? null : `node:${source}`,
    ...(operator === null ? [] : values),
  ]);

  return rules.length === 1 ? rules[0] : [combinator, ...rules];
}

/** Whether both are the same condition, as the server would read them. */
export function isSameCondition(one: ConditionForm, other: ConditionForm): boolean {
  return JSON.stringify(conditionOf(one)) === JSON.stringify(conditionOf(other));
}

/** What a rule can be given the field it looks at: the operators its answers take, and what they are. */
export function fieldOf(catalogue: ConditionCatalogue, source: SchemaNode | undefined) {
  return catalogue.fields.find((field) => field.type === source?.type);
}

/** How many values the operator takes, at least and at most. */
export function arityOf(catalogue: ConditionCatalogue, operator: Operator | null): { min: number; max: number } {
  const found = catalogue.operators.find((entry) => entry.operator === operator);

  return { min: found?.min_values ?? 0, max: found?.max_values ?? 0 };
}

/** The row looking at another field. It keeps its operator when the field takes it, and none of its values. */
export function withSource(row: RuleRow, source: SchemaNode | undefined, catalogue: ConditionCatalogue): RuleRow {
  const operators = fieldOf(catalogue, source)?.operators ?? [];
  const operator = row.operator && operators.includes(row.operator) ? row.operator : (operators[0] ?? null);

  return { ...row, source: source?.id ?? null, operator, values: [] };
}

/** The row with another operator, and as many of its values as the operator takes. */
export function withOperator(row: RuleRow, operator: Operator, catalogue: ConditionCatalogue): RuleRow {
  return { ...row, operator, values: row.values.slice(0, arityOf(catalogue, operator).max) };
}

/** Whether the row lacks its field, its operator or a value: the form can't be published until it is given. */
export function isIncomplete(row: RuleRow, catalogue: ConditionCatalogue): boolean {
  return row.source === null || row.operator === null || row.values.length < arityOf(catalogue, row.operator).min;
}

/** Whether the row looks at a field that is none of those it can look at. */
export function isOutOfScope(row: RuleRow, sources: Source[]): boolean {
  return row.source !== null && !sources.some(({ node }) => node.id === row.source);
}

/** What keeps rules from ever being met together, as the editor of a condition tells it. */
export interface Clash {
  /** The id of the field the rules leave nothing to be. */
  field: string | null;
  /**
   * The rows of the rules of the condition that have a part in it, in their order: those on the field, and those
   * that need another node shown whose own rules are on it.
   */
  rows: number[];
  /** The ids of the other nodes whose rules have a part in it. */
  nodes: string[];
  /** Whether the rules could be met together were it not for the limits of the field. */
  limited: boolean;
}

/** The row a rule at the place is edited in: a rule on its own is at no place, and in the first row. */
function rowAt(place: number[]): number {
  return place[0] ?? 0;
}

function distinct<T>(items: T[]): T[] {
  return [...new Set(items)];
}

function clashOf({ column, rules, others, limited }: Contradiction): Clash {
  const needing = others.flatMap((other) => (other.needed_by ? [other.needed_by] : []));

  return {
    field: sourceOf([null, column]),
    rows: distinct([...rules, ...needing].map(rowAt)).sort((one, other) => one - other),
    nodes: distinct(others.map((other) => other.node)),
    limited,
  };
}

/** What keeps a condition, or some of its rules, from ever being met: each clash once. */
export function clashesOf(
  issue: { contradictions: Contradiction[] } | { rules: { contradictions: Contradiction[] }[] },
): Clash[] {
  const contradictions =
    'contradictions' in issue ? issue.contradictions : issue.rules.flatMap((rule) => rule.contradictions);
  const clashes = new Map(contradictions.map(clashOf).map((clash) => [JSON.stringify(clash), clash]));

  return [...clashes.values()];
}

/** Every node of the schema by its id. */
export function nodesById(nodes: SchemaNode[], all = new Map<string, SchemaNode>()): Map<string, SchemaNode> {
  for (const node of nodes) {
    all.set(node.id, node);
    nodesById(node.children, all);
  }

  return all;
}

/**
 * The nodes whose conditions look at the node or, when what it holds goes with it, at any of that: they would be
 * left with a condition to complete. Those that go with it are not counted.
 */
export function dependentsOf(nodes: SchemaNode[], node: SchemaNode, withChildren: boolean): SchemaNode[] {
  const removed = withChildren ? nodesById([node]) : new Map([[node.id, node]]);

  return [...nodesById(nodes).values()].filter(
    (other) =>
      !removed.has(other.id) &&
      other.condition !== undefined &&
      rulesOf(other.condition).rules.some((rule) => removed.has(sourceOf(rule) ?? '')),
  );
}
