import { msg } from '@lingui/core/macro';
import type { MessageDescriptor } from '@lingui/core';

/** The palette a label's colour is taken from. */
export const labelColors = ['gray', 'red', 'orange', 'yellow', 'green', 'teal', 'blue', 'purple', 'pink'] as const;

export type LabelColor = (typeof labelColors)[number];

/** What reviewers mark the applications of a repository with. */
export interface Label {
  id: string;
  name: string;
  color: LabelColor;
}

/** What each colour is called, for those who can't tell them apart. */
export const labelColorNames: Record<LabelColor, MessageDescriptor> = {
  gray: msg({ comment: 'Colour of a label', message: 'Grey' }),
  red: msg({ comment: 'Colour of a label', message: 'Red' }),
  orange: msg({ comment: 'Colour of a label', message: 'Orange' }),
  yellow: msg({ comment: 'Colour of a label', message: 'Yellow' }),
  green: msg({ comment: 'Colour of a label', message: 'Green' }),
  teal: msg({ comment: 'Colour of a label', message: 'Teal' }),
  blue: msg({ comment: 'Colour of a label', message: 'Blue' }),
  purple: msg({ comment: 'Colour of a label', message: 'Purple' }),
  pink: msg({ comment: 'Colour of a label', message: 'Pink' }),
};

export const labelTones: Record<LabelColor, string> = {
  gray: 'bg-label-gray text-label-gray-fg',
  red: 'bg-label-red text-label-red-fg',
  orange: 'bg-label-orange text-label-orange-fg',
  yellow: 'bg-label-yellow text-label-yellow-fg',
  green: 'bg-label-green text-label-green-fg',
  teal: 'bg-label-teal text-label-teal-fg',
  blue: 'bg-label-blue text-label-blue-fg',
  purple: 'bg-label-purple text-label-purple-fg',
  pink: 'bg-label-pink text-label-pink-fg',
};

const shape = 'inline-block max-w-48 truncate rounded-badge px-2 py-0.5 text-xs font-badge whitespace-nowrap';

/** A label, in its colour. Its name is the reviewers', so it is cut short when it is long. */
export function LabelBadge({ label }: { label: Pick<Label, 'name' | 'color'> }) {
  return (
    <span className={`${shape} ${labelTones[label.color]}`} title={label.name}>
      {label.name}
    </span>
  );
}

/** The labels of an application, in the order they were put on it. */
export function LabelList({ labels }: { labels: Label[] }) {
  return (
    <span className="flex flex-wrap gap-1">
      {labels.map((label) => (
        <LabelBadge key={label.id} label={label} />
      ))}
    </span>
  );
}
