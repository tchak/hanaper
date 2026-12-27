import type { MessageDescriptor } from '@lingui/core';
import { msg } from '@lingui/core/macro';
import {
  Calendar,
  CalendarClock,
  DecimalsArrowRight,
  File,
  Group,
  Hash,
  Info,
  ListCheck,
  ListChecks,
  type LucideIcon,
  Repeat,
  Rows3,
  TextAlignStart,
  ToggleRight,
  Type,
} from 'lucide-react';

import type { NodeType } from './types';

/** How each type of node is shown: its icon and its name. */
export const nodeTypes: Record<NodeType, { icon: LucideIcon; name: MessageDescriptor }> = {
  page: {
    icon: File,
    name: msg({ comment: 'Type of form element: one of the pages a form is filled in over', message: 'Page' }),
  },
  section: {
    icon: Rows3,
    name: msg({ comment: 'Type of form element: a titled group of other elements', message: 'Section' }),
  },
  repetition: {
    icon: Repeat,
    name: msg({
      comment:
        'Type of form element: a block of elements the applicant fills in as many times as needed, such as once for each child',
      message: 'Repetition',
    }),
  },
  field_set: {
    icon: Group,
    name: msg({
      comment: 'Type of form element: a few fields that go together, such as those of an address, in a titled box',
      message: 'Field set',
    }),
  },
  notice: {
    icon: Info,
    name: msg({
      comment: 'Type of form element: an explanation or a warning shown in the form, with nothing to fill in',
      message: 'Notice',
    }),
  },
  text: {
    icon: Type,
    name: msg({ comment: 'Type of form element: a field that takes text', message: 'Text' }),
  },
  text_long: {
    icon: TextAlignStart,
    name: msg({
      comment: 'Type of form element: a field that takes text over several lines',
      message: 'Long text',
    }),
  },
  integer: {
    icon: Hash,
    name: msg({
      comment: 'Type of form element: a field that takes a number without decimals',
      message: 'Whole number',
    }),
  },
  float: {
    icon: DecimalsArrowRight,
    name: msg({
      comment: 'Type of form element: a field that takes a number that can have decimals',
      message: 'Decimal number',
    }),
  },
  date: {
    icon: Calendar,
    name: msg({ comment: 'Type of form element: a field that takes a date', message: 'Date' }),
  },
  datetime: {
    icon: CalendarClock,
    name: msg({
      comment: 'Type of form element: a field that takes a date and a time of day',
      message: 'Date and time',
    }),
  },
  boolean: {
    icon: ToggleRight,
    name: msg({ comment: 'Type of form element: a field that is switched on or off', message: 'Switch' }),
  },
  choice: {
    icon: ListCheck,
    name: msg({ comment: 'Type of form element: a field that takes one of a list of options', message: 'Choice' }),
  },
  choice_list: {
    icon: ListChecks,
    name: msg({
      comment: 'Type of form element: a field that takes several of a list of options',
      message: 'Multiple choice',
    }),
  },
};

/**
 * A type of field as the editor offers it. Two types that only differ by what their answers hold, such as a whole
 * number and a decimal one, are offered as one, with a setting that tells them apart.
 */
export interface FieldFamily {
  /** The type a field of the family has, while its setting is off when it has one. */
  base: NodeType;
  icon: LucideIcon;
  name: MessageDescriptor;
  variant?: {
    /** The type a field has once the setting is on. */
    type: NodeType;
    /** The switch that turns the setting on. */
    setting: MessageDescriptor;
    /** What turning the setting off costs the answers given to a field that was published with it on. */
    loss: MessageDescriptor;
    /** How a change to a form is told once the setting was turned on, and off. */
    turnedOn: MessageDescriptor;
    turnedOff: MessageDescriptor;
  };
}

/** The families of fields, in the order they are offered. */
export const fieldFamilies: FieldFamily[] = [
  {
    base: 'text',
    ...nodeTypes.text,
    variant: {
      type: 'text_long',
      setting: msg({
        comment:
          'Switch in the properties of a text field of a form: applicants can write over several lines, not only one',
        message: 'Allow several lines',
      }),
      loss: msg({
        comment:
          'Under the switch that lets a text field of a form take several lines, once it is turned off for a field that was published with it on',
        message: 'The answers already given will be put on one line.',
      }),
      turnedOn: msg({
        comment: 'A change to a text field of a form: applicants can write over several lines from now on',
        message: 'Now takes several lines',
      }),
      turnedOff: msg({
        comment: 'A change to a text field of a form: applicants can only write one line from now on',
        message: 'No longer takes several lines',
      }),
    },
  },
  {
    base: 'integer',
    icon: Hash,
    name: msg({
      comment: 'Type of form element: a field that takes a number, with or without decimals',
      message: 'Number',
    }),
    variant: {
      type: 'float',
      setting: msg({
        comment:
          'Switch in the properties of a number field of a form: applicants can give a number with decimals, not only a whole number',
        message: 'Allow decimals',
      }),
      loss: msg({
        comment:
          'Under the switch that lets a number field of a form take decimals, once it is turned off for a field that was published with it on',
        message: 'The answers already given will lose their decimals.',
      }),
      turnedOn: msg({
        comment: 'A change to a number field of a form: it takes numbers with decimals from now on',
        message: 'Now allows decimals',
      }),
      turnedOff: msg({
        comment: 'A change to a number field of a form: it only takes whole numbers from now on',
        message: 'No longer allows decimals',
      }),
    },
  },
  {
    base: 'date',
    ...nodeTypes.date,
    variant: {
      type: 'datetime',
      setting: msg({
        comment:
          'Switch in the properties of a date field of a form: applicants give a time of day along with the date',
        message: 'Ask for a time too',
      }),
      loss: msg({
        comment:
          'Under the switch that makes a date field of a form ask for a time of day, once it is turned off for a field that was published with it on',
        message: 'The answers already given will lose their time.',
      }),
      turnedOn: msg({
        comment: 'A change to a date field of a form: it asks for a time of day along with the date from now on',
        message: 'Now asks for a time too',
      }),
      turnedOff: msg({
        comment: 'A change to a date field of a form: it only asks for a date from now on, without a time of day',
        message: 'No longer asks for a time',
      }),
    },
  },
  { base: 'boolean', ...nodeTypes.boolean },
  {
    base: 'choice',
    ...nodeTypes.choice,
    variant: {
      type: 'choice_list',
      setting: msg({
        comment:
          'Switch in the properties of a choice field of a form: applicants can pick several of its options, not only one',
        message: 'Allow several options',
      }),
      loss: msg({
        comment:
          'Under the switch that lets a choice field of a form take several options, once it is turned off for a field that was published with it on',
        message: 'The answers already given will keep one option only.',
      }),
      turnedOn: msg({
        comment: 'A change to a choice field of a form: applicants can pick several of its options from now on',
        message: 'Now takes several options',
      }),
      turnedOff: msg({
        comment: 'A change to a choice field of a form: applicants can only pick one of its options from now on',
        message: 'No longer takes several options',
      }),
    },
  },
];

/** The family a type of field is in. Only a field has one. */
export function familyOf(type: NodeType): FieldFamily | undefined {
  return fieldFamilies.find((family) => family.base === type || family.variant?.type === type);
}

/** How a type is shown where one is picked: a field by its family, whose setting then tells its types apart. */
export function offered(type: NodeType): { icon: LucideIcon; name: MessageDescriptor } {
  return familyOf(type) ?? nodeTypes[type];
}

/** The types a new node can be, grouped by what they are for. A field starts as the first type of its family. */
export const nodeTypeGroups: { title: MessageDescriptor; types: NodeType[] }[] = [
  {
    title: msg({
      comment: 'Heading in the menu that adds an element to a form, above the elements that group others',
      message: 'Structure',
    }),
    types: ['section', 'repetition', 'field_set'],
  },
  {
    title: msg({
      comment: 'Heading in the menu that adds an element to a form, above the elements applicants fill in',
      message: 'Fields',
    }),
    types: fieldFamilies.map((family) => family.base),
  },
  {
    title: msg({
      comment: 'Heading in the menu that adds an element to a form, above the elements that only show something',
      message: 'Content',
    }),
    types: ['notice'],
  },
];
