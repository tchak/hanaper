import { sourceOf } from '../schema/conditions';
import type { Condition, ConditionRule, ConditionValue, NodeType, Operator, SchemaNode } from '../schema/types';
import { type Answers, answerKey, answerTo, isBlank, type Shown, withAnswer, withFilled } from './answers';

/** What a condition compares: a text, a number, a boolean, an option's id, those of several, or a date. */
type Value = string | number | boolean | string[];

/** A node where it is in the schema: what holds it, and the repetition it is in, if any. */
interface Placed {
  node: SchemaNode;
  parent: SchemaNode | null;
  repetition: SchemaNode | null;
}

/** The operators the answers of a field of each type take: those the server's catalogue gives them. */
export const operators: Partial<Record<NodeType, Operator[]>> = {
  text: ['blank?', 'present?'],
  text_long: ['blank?', 'present?'],
  integer: ['=', '!=', '<', '<=', '>', '>=', 'blank?', 'present?'],
  float: ['=', '!=', '<', '<=', '>', '>=', 'blank?', 'present?'],
  boolean: ['='],
  choice: ['=', '!=', 'in', 'not-in', 'blank?', 'present?'],
  choice_list: ['includes', 'excludes', 'blank?', 'present?'],
  date: ['=', '<', '<=', '>', '>=', 'blank?', 'present?'],
  datetime: ['=', '<', '<=', '>', '>=', 'blank?', 'present?'],
};

/** The nodes of the pages, each after what holds it, in the order of the schema. */
export function placed(pages: SchemaNode[]): Placed[] {
  const found: Placed[] = [];
  const visit = (nodes: SchemaNode[], parent: SchemaNode | null, repetition: SchemaNode | null) => {
    for (const node of nodes) {
      found.push({ node, parent, repetition });
      visit(node.children, node, node.type === 'repetition' ? node : repetition);
    }
  };
  visit(pages, null, null);

  return found;
}

/**
 * What the answers hide, by the key of each node, as the server tells it: a node whose condition doesn't hold of the
 * answers that are shown, and what such a node holds. A node in a repetition is hidden or shown in each row of its
 * own. A condition only looks at the fields ahead of its node, so one pass in the order of the schema settles each
 * field before what depends on it.
 */
export function hiddenBy(pages: SchemaNode[], answers: Answers): Set<string> {
  const all = placed(pages);
  const byId = new Map(all.map((place) => [place.node.id, place]));
  const hidden = new Set<string>();

  for (const { node, parent, repetition } of all) {
    const rows = repetition ? (answers.rows[repetition.id] ?? []).map((row) => row.key) : [null];

    for (const row of rows) {
      // A repetition is outside its own rows.
      const isHeld = parent !== null && hidden.has(answerKey(parent.id, parent === repetition ? null : row));
      const valueOf = (id: string): Value | null => {
        const source = byId.get(id);
        if (!source) return null;
        const key = answerKey(id, source.repetition ? row : null);

        return hidden.has(key) ? null : valueOfShown(answerTo(answers, source.node, source.repetition ? row : null));
      };
      const holds = node.condition === undefined || conditionHolds(node.condition, (id) => byId.get(id)?.node, valueOf);

      if (isHeld || !holds) hidden.add(answerKey(node.id, row));
    }
  }

  return hidden;
}

/**
 * The answers of a form that is filled in, with the read-only fields blank wherever the choice that fills them in is
 * hidden or has no answer, as the server works them out. What they were filled in with stays in the answers that are
 * kept, for when the choice is shown again.
 *
 * The choices are taken in the order of the schema, as what one fills in can hide or show the next.
 */
export function withReadOnly(pages: SchemaNode[], answers: Answers): Answers {
  const all = placed(pages);
  const readOnly = new Set(all.filter(({ node }) => node.read_only).map(({ node }) => node.id));
  let settled = answers;

  for (const { node: choice, repetition } of all) {
    const fields = (choice.options?.fills ?? []).map((fill) => fill.node).filter((field) => readOnly.has(field));
    if (fields.length === 0) continue;

    const hidden = hiddenBy(pages, settled);
    const rows = repetition ? (answers.rows[repetition.id] ?? []).map((row) => row.key) : [null];

    for (const row of rows) {
      const key = answerKey(choice.id, row);
      if (key in settled.values && !hidden.has(key)) continue;

      for (const field of fields) {
        const filled = answerKey(field, row);
        if (filled in settled.values) settled = withFilled(withAnswer(settled, filled, null), filled, null);
      }
    }
  }

  return settled;
}

/**
 * Whether the condition holds of the answers. One that can't be resolved against the fields, as one in the making,
 * hides nothing: a published schema has none.
 */
export function conditionHolds(
  condition: Condition,
  fieldOf: (id: string) => Pick<SchemaNode, 'type'> | undefined,
  valueOf: (id: string) => Value | null,
): boolean {
  if (!isResolved(condition, fieldOf)) return true;

  return holds(condition, fieldOf, valueOf);
}

function isGroup(condition: Condition): condition is ['and' | 'or', ...Condition[]] {
  return condition[0] === 'and' || condition[0] === 'or';
}

function isResolved(condition: Condition, fieldOf: (id: string) => Pick<SchemaNode, 'type'> | undefined): boolean {
  if (isGroup(condition)) {
    const [, ...operands] = condition;

    return operands.every((operand) => isResolved(operand, fieldOf));
  }

  const rule = condition as ConditionRule;
  const [operator, , ...values] = rule;
  const isComplete = operator === 'blank?' || operator === 'present?' || values.length > 0;
  const id = sourceOf(rule);
  const field = id === null ? undefined : fieldOf(id);

  return operator !== null && isComplete && field !== undefined && (operators[field.type] ?? []).includes(operator);
}

function holds(
  condition: Condition,
  fieldOf: (id: string) => Pick<SchemaNode, 'type'> | undefined,
  valueOf: (id: string) => Value | null,
): boolean {
  if (isGroup(condition)) {
    const [group, ...operands] = condition;
    const each = (operand: Condition) => holds(operand, fieldOf, valueOf);

    return group === 'and' ? operands.every(each) : operands.some(each);
  }

  const rule = condition as ConditionRule;
  const [operator, , ...values] = rule;
  // A condition that is resolved names the field of each of its rules.
  const id = sourceOf(rule)!;
  const field = fieldOf(id) as Pick<SchemaNode, 'type'>;
  const answer = valueOf(id);
  const isUnanswered =
    answer === null ||
    (typeof answer === 'string' && isBlank(answer)) ||
    (Array.isArray(answer) && answer.length === 0);

  if (operator === 'blank?') return isUnanswered;
  if (isUnanswered) return false;
  if (operator === 'present?') return true;

  return predicateHolds(operator as Operator, field.type, answer as Value, values);
}

/** Whether an answer is what the operator and the values of a rule ask. One of another type than they are never is. */
function predicateHolds(operator: Operator, type: NodeType, answer: Value, values: ConditionValue[]): boolean {
  const [value] = values;

  switch (type) {
    case 'integer':
    case 'float':
      return typeof answer === 'number' && typeof value === 'number' && compares(operator, Math.sign(answer - value));
    case 'boolean':
      return typeof answer === 'boolean' && answer === value;
    case 'choice': {
      if (typeof answer !== 'string') return false;
      const isAmong = values.includes(answer);

      return operator === '=' || operator === 'in' ? isAmong : !isAmong;
    }
    case 'choice_list':
      return Array.isArray(answer) && (operator === 'includes') === answer.includes(value as string);
    case 'date':
    case 'datetime': {
      if (typeof answer !== 'string' || typeof value !== 'string') return false;
      const [one, other] = [moment(answer), moment(value)];

      return compares(operator, one < other ? -1 : one > other ? 1 : 0);
    }
    default:
      return false;
  }
}

function compares(operator: Operator, sign: number): boolean {
  switch (operator) {
    case '=':
      return sign === 0;
    case '!=':
      return sign !== 0;
    case '<':
      return sign < 0;
    case '<=':
      return sign <= 0;
    case '>':
      return sign > 0;
    case '>=':
      return sign >= 0;
    default:
      return false;
  }
}

/** A date, or a date and a time to the minute, written so that two compare as they come in time. */
function moment(written: string): string {
  return written.slice(0, 'YYYY-MM-DDTHH:MM'.length);
}

/** What a condition compares of an answer. */
export function valueOfShown(shown: Shown | null): Value | null {
  if (shown === null) return null;

  switch (shown.type) {
    case 'choice':
      return shown.value.id;
    case 'choice_list':
      return shown.value.map((option) => option.id);
    default:
      return shown.value;
  }
}
