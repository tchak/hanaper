export type NodeType =
  | 'section'
  | 'repetition'
  | 'notice'
  | 'text'
  | 'integer'
  | 'float'
  | 'date'
  | 'boolean'
  | 'choice';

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
  /** Only a section or a repetition has any. */
  children: SchemaNode[];
  required?: boolean;
  max_length?: number | null;
  min?: number | null;
  max?: number | null;
  /** Whether a date has to be in the past. */
  past?: boolean;
  level?: 'info' | 'warning';
  options?: { source: 'inline'; items: ChoiceOption[] } | { source: 'list'; list_id: string };
}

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
}

/** Where a list of nodes is, as far as what it may hold goes. */
export interface Place {
  /** How many sections it is in, counted from the repetition it is in when there is one. */
  sections: number;
  isRepeated: boolean;
  /** Whether it is in a node for the reviewers only, whose nodes are for them too. */
  isForReviewers: boolean;
}

export const top: Place = { sections: 0, isRepeated: false, isForReviewers: false };

/**
 * Why a node is for the reviewers only and stays so, when it has to: the node that holds it is, or it was published
 * as theirs. The server would undo or refuse anything else.
 */
export type AudienceLock = 'parent' | 'published';

/** Where the nodes a section or a repetition holds are, given where it is itself. */
export function within(node: SchemaNode, place: Place): Place {
  const isForReviewers = node.audience === 'reviewers';

  return node.type === 'repetition'
    ? { sections: 0, isRepeated: true, isForReviewers }
    : { sections: place.sections + 1, isRepeated: place.isRepeated, isForReviewers };
}

/** Whether a node of the type fits there: the server would refuse one that doesn't. */
export function fits(type: NodeType, place: Place, limits: SchemaLimits): boolean {
  if (type === 'repetition') return !place.isRepeated;
  if (type === 'section') {
    return place.sections < (place.isRepeated ? limits.repeated_section_depth : limits.section_depth);
  }

  return true;
}

export function holdsNodes(node: SchemaNode): boolean {
  return node.type === 'section' || node.type === 'repetition';
}

/** How many nodes there are in the list and in what they hold. */
export function count(nodes: SchemaNode[]): number {
  return nodes.reduce((total, node) => total + 1 + count(node.children), 0);
}
