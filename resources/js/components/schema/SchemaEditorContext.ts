import { createContext, type RefObject, useContext } from 'react';

import type { FormProps } from '../Form';
import type { Folding } from './folding';
import type { NeverMet, NodeType, Place, SchemaLimits, SchemaNode } from './types';

/**
 * What the cards of a schema share to change it. It stays the same from a change to the next: every card is drawn
 * again when it doesn't, of which there can be hundreds. What does change is in `Schema`.
 */
export interface SchemaEditor {
  repositoryId: string;
  limits: SchemaLimits;
  /** Whether the schema holds as many nodes as it can: the server would refuse another. */
  isFull: boolean;
  /** Whether applications are approved as they are submitted, unless their reviewers have a field to answer first. */
  approvesOnSubmission: boolean;
  /**
   * Opens the properties of a node to be added: first in `parent`, or right after `after`. It is at `place` there,
   * which a page has none of, nor a parent.
   */
  add: (type: NodeType, place: Place | null, parent: string | null, after: string | null) => void;
  /** Opens the properties of the node, which is at `place`, unless it is a page. */
  edit: (node: SchemaNode, place: Place | null) => void;
  /**
   * Moves the node first in `parent`, or right after `after`. Only a page has no parent. Does nothing while another
   * move is on its way, and tells whether it did.
   */
  move: (node: SchemaNode, parent: string | null, after: string | null, options?: MoveOptions) => boolean;
  /** The id of the node being moved that the focus goes after, until it does. */
  followed: RefObject<string | null>;
  /** Has the schema loaded again when a change to it came too late, in place of the page of the error. */
  onHttpException: NonNullable<FormProps['onHttpException']>;
  /** What is folded of the schema. */
  folding: Folding;
}

export interface MoveOptions {
  /** Whether the focus goes after the node. */
  isFollowed?: boolean;
  /** Called when the node stays where it is after all, as when the server refuses the move. */
  onFailure?: () => void;
}

/** The schema being edited, for what has to look further than a node. A card leaves it to the parts that do. */
export interface Schema {
  /** The whole schema: its pages, and what they hold. */
  nodes: SchemaNode[];
  /** Every node of the schema by its id. */
  byId: ReadonlyMap<string, SchemaNode>;
  /** The numbers of the sections by their ids, for those that have one. */
  numbers: ReadonlyMap<string, string>;
  /** Whether the condition of the node lacks something, which keeps the form from being published. */
  hasConditionToComplete: (node: SchemaNode) => boolean;
  /** What keeps the condition of the node from ever being met, which keeps the form from being published too. */
  neverMet: (node: SchemaNode) => NeverMet | undefined;
}

export const SchemaEditorContext = createContext<SchemaEditor | null>(null);
export const SchemaContext = createContext<Schema | null>(null);

export function useSchemaEditor(): SchemaEditor {
  return provided(useContext(SchemaEditorContext));
}

export function useSchema(): Schema {
  return provided(useContext(SchemaContext));
}

function provided<T>(value: T | null): T {
  if (!value) throw new Error('The cards of a schema are shown inside its editor.');

  return value;
}
