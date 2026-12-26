import { useLingui } from '@lingui/react/macro';
import { useState } from 'react';

import { DatePicker } from '../DatePicker';
import { NumberField } from '../NumberField';
import { Select } from '../Select';
import { TextField } from '../TextField';
import { canShow, namedBy } from './cells';
import { OptionCell } from './OptionCell';
import { useSchemaEditor } from './SchemaEditorContext';
import type { SchemaNode } from './types';
import { symbolOf } from './units';

interface Props {
  name: string;
  /** The field that the option fills in. */
  field: SchemaNode;
  /** What it fills it in with, as a cell has it. Blank, it has nothing for it. */
  value: string;
  onChange: (value: string) => void;
}

/** What an option fills in a field with, typed the way the field is answered. */
export function CellField({ name, field, value, onChange }: Props) {
  const { t, i18n } = useLingui();
  const { decimals } = useSchemaEditor().limits;
  // What the field for the type can't show is there to be read and corrected as it is written. It stays a text until
  // it is saved, rather than turn into another field, and lose the focus, while it is typed.
  const [isAsWritten] = useState(() => !isShown(field, value, decimals));
  const common = { name, label: field.label };
  const nothing = t({
    comment:
      'Choice of what an option of a choice field fills in another field with: nothing, which leaves the field as it is',
    message: 'Nothing',
  });

  switch (isAsWritten ? 'text' : field.type) {
    case 'integer':
    case 'float':
      return (
        <NumberField
          {...common}
          unit={field.unit ? symbolOf(i18n, field.unit) : undefined}
          formatOptions={{ maximumFractionDigits: field.type === 'integer' ? 0 : decimals }}
          value={value === '' ? null : Number(value)}
          onChange={(number) => onChange(number === null ? '' : String(number))}
        />
      );
    case 'date':
    case 'datetime':
      return (
        <DatePicker
          {...common}
          withTime={field.type === 'datetime'}
          value={value || null}
          onChange={(date) => onChange(date ?? '')}
        />
      );
    case 'boolean':
      return (
        <Select
          {...common}
          selectedKey={value || 'none'}
          onSelectionChange={(key) => onChange(key === 'none' ? '' : String(key))}
          options={[
            { id: 'none', name: nothing },
            {
              id: 'true',
              name: t({
                comment: 'Choice of what an option of a choice field fills in a yes or no field with',
                message: 'Yes',
              }),
            },
            {
              id: 'false',
              name: t({
                comment: 'Choice of what an option of a choice field fills in a yes or no field with',
                message: 'No',
              }),
            },
          ]}
        />
      );
    case 'choice':
      return <OptionCell name={name} field={field} value={value} onChange={onChange} nothing={nothing} />;
    default:
      return <TextField {...common} multiline={field.type === 'text_long'} value={value} onChange={onChange} />;
  }
}

/**
 * Whether the field for the type shows what the cell has. A choice that lists its options shows the one the cell
 * names. One that leaves them to an option set tells what names none as it is written, in the same field.
 */
function isShown(field: SchemaNode, cell: string, decimals: number): boolean {
  if (field.type !== 'choice' || field.options?.source !== 'inline') return canShow(field.type, cell, decimals);

  return cell.trim() === '' || namedBy(field.options.items, cell) !== undefined;
}
