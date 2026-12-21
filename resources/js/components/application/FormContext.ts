import { createContext, useContext } from 'react';

import type { ChoiceOption, SchemaNode } from '../schema/types';
import type { Answers, Row, Shown } from './answers';

export interface FormContextValue {
  application: string;
  answers: Answers;
  /** The keys of the nodes the answers hide. */
  hidden: Set<string>;
  /** The numbers of the sections by their keys, for those that have one. */
  numbers: ReadonlyMap<string, string>;
  /** Why the server refused the last answer to a field, by the field's key, or a row added, by its repetition. */
  refused: Record<string, string>;
  /** Why the server refused to submit the form, by the keys of the fields, in the rows the form's own rules tell. */
  invalid: Record<string, string>;
  /** All the options of the choices that leave few enough of them to an option set to be shown whole. */
  listed: Record<string, ChoiceOption[]>;
  /** How many options a choice has at most to be shown whole. */
  fewOptions: number;
  /** How many entries a repetition holds at most. */
  maxRows: number;
  /** Whether the answers can only be read: once the server takes no more of them, as when the application was submitted meanwhile. */
  isReadOnly: boolean;
  /** Gives the field an answer, or takes its answer away. One that is typed is saved once the typing stops. */
  answer: (field: SchemaNode, row: string | null, shown: Shown | null, options?: { isTyped?: boolean }) => void;
  /** Saves what is still being typed, as when a field is left. */
  flush: () => void;
  addRow: (repetition: SchemaNode) => void;
  moveRow: (repetition: SchemaNode, index: number, by: -1 | 1) => void;
  removeRow: (repetition: SchemaNode, row: string) => void;
  restoreRow: (repetition: SchemaNode, row: Row) => void;
}

export const FormContext = createContext<FormContextValue | null>(null);

export function useForm(): FormContextValue {
  const form = useContext(FormContext);

  if (!form) throw new Error('A field of a form is only shown in one.');

  return form;
}
