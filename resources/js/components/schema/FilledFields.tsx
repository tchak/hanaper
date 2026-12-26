import { Plural, Trans, useLingui } from '@lingui/react/macro';
import { Trash2, Undo2 } from 'lucide-react';

import { IconButton } from '../IconButton';
import { muted } from '../styles';
import type { StagedFill } from './optionImport';
import { useSchema } from './SchemaEditorContext';
import type { Fill } from './types';

interface Props {
  fills: Fill[];
  /** The fields that are no longer to be filled in, by their ids. */
  removed: string[];
  onRemovedChange: (removed: string[]) => void;
  /** Whether the choice is one of a single option: any other fills in nothing. */
  isSingle: boolean;
  /** What the server refused of the fields to fill in. */
  error?: string;
}

/** The fields that picking an option of a choice fills in, each of which can be left for applicants to fill in. */
export function FilledFields({ fills, removed, onRemovedChange, isSingle, error }: Props) {
  const { t } = useLingui();
  const { byId } = useSchema();

  if (!isSingle) {
    return (
      <p className={muted}>
        <Trans>Only a choice of a single option fills in other fields: this one no longer will once it is saved.</Trans>
      </p>
    );
  }

  return (
    <section className="flex flex-col gap-2">
      <Heading />
      <ul className="flex flex-col gap-2">
        {fills.map((fill) => {
          const isRemoved = removed.includes(fill.node);
          const others = removed.filter((node) => node !== fill.node);
          const label = byId.get(fill.node)?.label ?? fill.node;

          return (
            <li key={fill.node} className="flex items-center justify-between gap-2 text-sm">
              <span className={`min-w-0 wrap-anywhere text-fg ${isRemoved ? 'line-through opacity-60' : ''}`}>
                <FilledField fill={fill} />
              </span>
              {isRemoved ? (
                <IconButton
                  onPress={() => onRemovedChange(others)}
                  label={t({
                    comment:
                      'Accessible name of the button that has a choice field fill in another field after all; {label} is what the other field is called',
                    message: `Keep filling in ${label}`,
                  })}
                  tooltip={t({
                    comment: 'Tooltip of the button that has a choice field fill in another field after all',
                    message: 'Keep filling in',
                  })}
                >
                  <Undo2 className="size-4" />
                </IconButton>
              ) : (
                <IconButton
                  onPress={() => onRemovedChange([...others, fill.node])}
                  label={t({
                    comment:
                      'Accessible name of the button that stops a choice field from filling in another field; {label} is what the other field is called',
                    message: `Stop filling in ${label}`,
                  })}
                  tooltip={t({
                    comment: 'Tooltip of the button that stops a choice field from filling in another field',
                    message: 'Stop filling in',
                  })}
                >
                  <Trash2 className="size-4" />
                </IconButton>
              )}
            </li>
          );
        })}
      </ul>
      {error && (
        <p role="alert" className="text-sm text-error">
          {error}
        </p>
      )}
    </section>
  );
}

/** The fields that an imported list fills in, with how many of its cells can't. */
export function StagedFields({ fills }: { fills: StagedFill[] }) {
  return (
    <section className="flex flex-col gap-2">
      <Heading />
      <ul className="flex flex-col gap-2">
        {fills.map((fill) => (
          <li key={fill.node} className="flex flex-col text-sm wrap-anywhere text-fg">
            <span>
              <FilledField fill={fill} />
            </span>
            {fill.unread > 0 && (
              <span className="text-fg-muted">
                <Plural
                  value={fill.unread}
                  one="# cell can't be read for this field, and is ignored"
                  other="# cells can't be read for this field, and are ignored"
                  comment="Under a field of a form that the column of an imported file fills in: how many cells of the column have something the field doesn't take, such as a word for a number"
                />
              </span>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}

function Heading() {
  return (
    <p className="text-sm font-medium text-fg">
      <Trans comment="Heading above the fields of a form that are filled in from the option picked in a choice field">
        Fields filled in from the option
      </Trans>
    </p>
  );
}

function FilledField({ fill: { node, column } }: { fill: Fill }) {
  const { byId } = useSchema();
  const label = byId.get(node)?.label ?? node;
  if (!column) return label;

  const { index, header } = column;
  const number = index + 1;

  return header === null ? (
    <Trans comment="A field that is filled in from the option picked in a choice field: {label} is the field, and {number} the place of the column of the imported file it is filled in from">
      {label}, from column {number}
    </Trans>
  ) : (
    <Trans comment="A field that is filled in from the option picked in a choice field: {label} is the field, and {header} the name of the column of the imported file it is filled in from">
      {label}, from the column “{header}”
    </Trans>
  );
}
