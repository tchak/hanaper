import { createContext, useContext } from 'react';

import type { NodeType, SchemaLimits, SchemaNode } from './types';

/** What the cards of a schema share: the repository they edit, and what the page does for them. */
export interface SchemaEditor {
  repositoryId: string;
  limits: SchemaLimits;
  /** Whether a change is on its way to the server, during which no other is sent. */
  isBusy: boolean;
  /** Whether the schema holds as many nodes as it can: the server would refuse another. */
  isFull: boolean;
  isFolded: (node: SchemaNode) => boolean;
  setFolded: (node: SchemaNode, isFolded: boolean) => void;
  /** Opens the properties of a node to be added first in `parent`, or right after `after`. */
  add: (type: NodeType, parent: string | null, after: string | null) => void;
  /** Opens the properties of the node. */
  edit: (node: SchemaNode) => void;
  move: (node: SchemaNode, parent: string | null, after: string | null) => void;
}

export const SchemaEditorContext = createContext<SchemaEditor | null>(null);

export function useSchemaEditor(): SchemaEditor {
  const editor = useContext(SchemaEditorContext);

  if (!editor) throw new Error('The cards of a schema are shown inside its editor.');

  return editor;
}
