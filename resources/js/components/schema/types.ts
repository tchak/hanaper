import type { Unit } from './units';

export type NodeType =
  | 'page'
  | 'section'
  | 'repetition'
  | 'field_set'
  | 'notice'
  | 'text'
  | 'text_long'
  | 'integer'
  | 'float'
  | 'date'
  | 'datetime'
  | 'boolean'
  | 'choice'
  | 'choice_list';

/**
 * When a node is shown, as the server writes it: `and` or `or` over rules, or a rule on its own. A rule is its
 * operator, its source (`node:` followed by the id of a field), then its values. One in the making has `null` for
 * the operator or the source it lacks, and no value.
 */
export type Condition = ['and' | 'or', ...Condition[]] | ConditionRule;

export type ConditionRule = [operator: Operator | null, source: string | null, ...values: ConditionValue[]];

export type Operator =
  | '='
  | '!='
  | '<'
  | '<='
  | '>'
  | '>='
  | 'in'
  | 'not-in'
  | 'includes'
  | 'excludes'
  | 'blank?'
  | 'present?';

/**
 * What a rule compares the answer to its source to: a number, whether a switch is on, the id of an option, or a
 * date written out as `2024-05-10`, with a time as `2024-05-10T14:30`.
 */
export type ConditionValue = number | boolean | string;

/** A condition with the fields its rules look at, as the schema it is from has them. */
export interface DescribedCondition {
  condition: Condition;
  sources: ConditionSource[];
}

export type ConditionSource = Pick<SchemaNode, 'id' | 'label' | 'type' | 'unit' | 'options'>;

export interface ChoiceOption {
  id: string;
  label: string;
  value: string | null;
}

/** A node of a schema, as the server writes it: what every node has, and what its type adds. */
export interface SchemaNode {
  id: string;
  /** How many times its properties were changed: the server refuses to save them over a later change. */
  edits: number;
  type: NodeType;
  label: string;
  description: string | null;
  audience: 'everyone' | 'reviewers';
  /** Whether only the option picked in a choice fills the field in. Left out when it doesn't. */
  read_only?: boolean;
  /** Left out for a node that is always shown. */
  condition?: Condition;
  /** Only a page, a section, a repetition or a field set has any. */
  children: SchemaNode[];
  required?: boolean;
  max_length?: number | null;
  /** A number for a number, and written out for a date (`2024-05-10`) or a date and a time (`2024-05-10T14:30:00`). */
  min?: Bound | null;
  max?: Bound | null;
  /** What a number and its bounds are counted in, if anything. */
  unit?: Unit | null;
  /** Whether a date has to be in the past. */
  past?: boolean;
  /** Whether a number has to be positive, zero included. */
  positive?: boolean;
  level?: 'info' | 'warning';
  options?: InlineOptions | OptionSetOptions;
}

/** The options a choice lists itself. */
export interface InlineOptions {
  source: 'inline';
  items: FillingOption[];
  /** The fields that picking one of the options fills in. Left out when there are none. */
  fills?: Fill[];
}

/** An option, with what it fills in other fields with, by their ids, written as the cells of a file are. */
export interface FillingOption extends ChoiceOption {
  cells?: Record<string, string>;
}

/** The options an option set keeps for a choice: the set, and the version of its options the choice goes by. */
export interface OptionSetOptions {
  source: 'option_set';
  option_set_id: string;
  version: number;
  /** The fields that picking one of the options fills in. Left out when there are none. */
  fills?: Fill[];
}

/** A field that picking an option of a choice fills in, from a column of the file the options were imported from. */
export interface Fill {
  /** The id of the field. */
  node: string;
  /** The column, or none when what fills the field in was typed for each option. */
  column: FillColumn | null;
}

export interface FillColumn {
  /** Its place, from 0. */
  index: number;
  /** What the first row of the file called it, if it named the columns. */
  header: string | null;
}

/** What a page is told of the options an option set keeps goes by: the set and the version, written out. */
export function setKey({ option_set_id, version }: OptionSetOptions): string {
  return `${option_set_id}@${version}`;
}

export type Bound = number | string;

export interface SchemaLimits {
  /** How many nodes a schema holds in all. */
  nodes: number;
  /** How deep sections nest outside a repetition, and inside one. */
  section_depth: number;
  repeated_section_depth: number;
  /** How many options a choice lists itself. */
  inline_options: number;
  /** How many decimals a decimal number keeps. */
  decimals: number;
  /** How many characters a text field can be let take at most. */
  text_length: number;
}

/** Where a list of nodes is, as far as what it may hold goes. */
export interface Place {
  /** How many sections it is in, counted from the repetition it is in when there is one. */
  sections: number;
  isRepeated: boolean;
  /** Whether it is in a field set, which holds no node that holds others. */
  isInFieldSet: boolean;
  /** Whether it is in a node for the reviewers only, whose nodes are for them too. */
  isForReviewers: boolean;
}

/** Directly on a page. */
export const onPage: Place = { sections: 0, isRepeated: false, isInFieldSet: false, isForReviewers: false };

/**
 * Why a node is for the reviewers only and stays so, when it has to: the node that holds it is, or it was published
 * as theirs. The server would undo or refuse anything else.
 */
export type AudienceLock = 'parent' | 'published';

/** Where the nodes a page, a section, a repetition or a field set holds are, given where it is itself. */
export function within(node: Pick<SchemaNode, 'type' | 'audience'>, place: Place): Place {
  if (node.type === 'page') return onPage;

  const isForReviewers = node.audience === 'reviewers';

  if (node.type === 'repetition') return { sections: 0, isRepeated: true, isInFieldSet: false, isForReviewers };
  if (node.type === 'field_set') return { ...place, isInFieldSet: true, isForReviewers };

  return { ...place, sections: place.sections + 1, isForReviewers };
}

/** Whether a node of the type fits there: the server would refuse one that doesn't. A page only goes among others. */
export function fits(type: NodeType, place: Place, limits: SchemaLimits): boolean {
  if (type === 'page') return false;
  if (place.isInFieldSet && containers.has(type)) return false;
  if (type === 'repetition') return !place.isRepeated;
  if (type === 'section') {
    return place.sections < (place.isRepeated ? limits.repeated_section_depth : limits.section_depth);
  }

  return true;
}

/** Whether a node of the type takes text: on one line, or over several. */
export function isText(type: NodeType): boolean {
  return type === 'text' || type === 'text_long';
}

/** Whether a node of the type has options to pick from: one of them, or several. */
export function hasOptions(type: NodeType): boolean {
  return type === 'choice' || type === 'choice_list';
}

const containers = new Set<NodeType>(['page', 'section', 'repetition', 'field_set']);

export function holdsNodes(node: SchemaNode): boolean {
  return containers.has(node.type);
}

/** How many nodes there are in the list and in what they hold. */
export function count(nodes: SchemaNode[]): number {
  return nodes.reduce((total, node) => total + 1 + count(node.children), 0);
}

/** What a property of a node was and what it is. */
interface Values<T> {
  before: T;
  after: T;
}

/** A property of a node that publishing would change, as the server's diff of two schemas tells it. */
export type PropertyChange =
  | ({ property: 'label' } & Values<string>)
  | ({ property: 'description' } & Values<string | null>)
  | ({ property: 'audience' } & Values<SchemaNode['audience']>)
  | ({ property: 'type' } & Values<{ type: NodeType }>)
  | ({ property: 'read_only' | 'required' | 'past' | 'positive' } & Values<boolean>)
  | ({ property: 'max_length' } & Values<number | null>)
  | ({ property: 'unit' } & Values<Unit | null>)
  | ({ property: 'min' | 'max' } & Values<Bound | null>)
  | ({ property: 'level' } & Values<NonNullable<SchemaNode['level']>>)
  | { property: 'option_added' | 'option_removed'; label: string }
  | ({ property: 'option_label' } & Values<string>)
  | ({ property: 'option_value'; label: string } & Values<string | null>)
  | { property: 'options_reordered' | 'options_source' }
  /** How many more options changed the same way than are told one by one, where an option set keeps them. */
  | { property: 'other_options'; change: 'added' | 'removed' | 'renamed' | 'revalued' | 'refilled'; count: number }
  /** Another field that picking an option fills in from now on, or no longer does. */
  | { property: 'filled'; id: string; label: string; header: string | null }
  | { property: 'unfilled'; id: string; label: string }
  /** The option fills in other fields with something else. */
  | { property: 'option_fills'; label: string }
  | ({ property: 'condition' } & Values<DescribedCondition | null>);

/**
 * A node that one schema has and the other doesn't, or has otherwise: the node as the new schema has it, or as the
 * old one had it once it is gone.
 */
export type NodeChange = Omit<SchemaNode, 'edits' | 'children'> & {
  /** The labels of the nodes that hold it, from the top of the schema. */
  path: string[];
  /** The fields its condition looks at, as the schema it is told from has them. */
  condition_sources?: ConditionSource[];
} & (
    | { change: 'added' | 'removed' }
    | {
        change: 'changed';
        /** Whether it went to another node, or to another place among the nodes it stayed with. */
        moved: boolean;
        properties: PropertyChange[];
      }
  );

/**
 * Something the schemas a form went through ask or asked to be filled in, as the server's aggregate of them tells
 * it: a field, or a repetition, which comes ahead of the fields it repeats.
 */
export type AggregateFillable = Omit<SchemaNode, 'edits' | 'children'> & {
  /** The labels of the nodes that hold it, from the top of the schema. */
  path: string[];
  /** The repetition it is in, which it is then filled in for each row of. */
  repetition: string | null;
  /** Whether the latest of the schemas no longer asks for it. */
  removed: boolean;
};

/** A field that rules leave nothing to be, which keeps them from ever holding together, as the server tells it. */
export interface Contradiction {
  /** The field, as a rule names it: `node:<id>`. */
  column: string;
  /** The place of each of the rules on it in the condition of the node. Empty for a rule on its own. */
  rules: number[][];
  /**
   * The rules on it in the conditions of other nodes, which have to be shown for the node to be: each with the place
   * of the rule of the node that needs its node shown, or none when what holds the node does.
   */
  others: { node: string; place: number[]; needed_by: number[] | null }[];
  /** Whether the rules would hold together were it not for the limits of the field, such as its bounds. */
  limited: boolean;
}

/** What a schema lacks to be published. */
export type SchemaIssue =
  | { issue: 'no_fields' }
  | { issue: 'empty_container' | 'incomplete_condition' | 'never_filled'; id: string; label: string }
  /** No answers get the node shown. */
  | { issue: 'never_shown'; id: string; label: string; contradictions: Contradiction[] }
  /** The node can be shown, but never for the rules at these places, any of which its condition holds by. */
  | {
      issue: 'rules_never_hold';
      id: string;
      label: string;
      rules: { place: number[]; contradictions: Contradiction[] }[];
    };

/** A condition that no answers meet, or that none meet by some of its rules. */
export type NeverMet = Extract<SchemaIssue, { issue: 'never_shown' | 'rules_never_hold' }>;
