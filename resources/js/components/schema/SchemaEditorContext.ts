import { createContext, useContext } from 'react';

import type { SourceLookup } from './conditionWording';
import type { NodeType, Place, SchemaLimits, SchemaNode } from './types';

/** What the cards of a schema share: the repository they edit, and what the page does for them. */
export interface SchemaEditor {
  repositoryId: string;
  /** The whole schema, from its top. */
  nodes: SchemaNode[];
  /** A node of the schema by its id, for the conditions that look at it. */
  nodeOf: SourceLookup;
  /** Whether the condition of the node lacks something, which keeps the form from being published. */
  hasConditionToComplete: (node: SchemaNode) => boolean;
  limits: SchemaLimits;
  /** Whether the schema holds as many nodes as it can: the server would refuse another. */
  isFull: boolean;
  isFolded: (node: SchemaNode) => boolean;
  setFolded: (node: SchemaNode, isFolded: boolean) => void;
  /** Opens the properties of a node to be added at `place`: first in `parent`, or right after `after`. */
  add: (type: NodeType, place: Place, parent: string | null, after: string | null) => void;
  /** Opens the properties of the node, which is at `place`. */
  edit: (node: SchemaNode, place: Place) => void;
  /** Moves the node first in `parent`, or right after `after`. Does nothing while another move is on its way. */
  move: (node: SchemaNode, parent: string | null, after: string | null) => void;
}

export const SchemaEditorContext = createContext<SchemaEditor | null>(null);

export function useSchemaEditor(): SchemaEditor {
  const editor = useContext(SchemaEditorContext);

  if (!editor) throw new Error('The cards of a schema are shown inside its editor.');

  return editor;
}
