import type { MessageDescriptor } from '@lingui/core';
import { msg } from '@lingui/core/macro';
import {
  Calendar,
  CalendarClock,
  DecimalsArrowRight,
  Hash,
  Info,
  ListChecks,
  type LucideIcon,
  Repeat,
  Rows3,
  SquareCheck,
  Type,
} from 'lucide-react';

import type { NodeType } from './types';

/** How each type of node is shown: its icon and its name. */
export const nodeTypes: Record<NodeType, { icon: LucideIcon; name: MessageDescriptor }> = {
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
    icon: SquareCheck,
    name: msg({ comment: 'Type of form element: a field that is ticked or not', message: 'Checkbox' }),
  },
  choice: {
    icon: ListChecks,
    name: msg({ comment: 'Type of form element: a field that takes one of a list of options', message: 'Choice' }),
  },
};

/** The types a new node can be, grouped by what they are for. */
export const nodeTypeGroups: { title: MessageDescriptor; types: NodeType[] }[] = [
  {
    title: msg({
      comment: 'Heading in the menu that adds an element to a form, above the elements that group others',
      message: 'Structure',
    }),
    types: ['section', 'repetition'],
  },
  {
    title: msg({
      comment: 'Heading in the menu that adds an element to a form, above the elements applicants fill in',
      message: 'Fields',
    }),
    types: ['text', 'integer', 'float', 'date', 'datetime', 'boolean', 'choice'],
  },
  {
    title: msg({
      comment: 'Heading in the menu that adds an element to a form, above the elements that only show something',
      message: 'Content',
    }),
    types: ['notice'],
  },
];
