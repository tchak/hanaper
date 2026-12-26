import { useLingui } from '@lingui/react/macro';
import { useState } from 'react';

import { DatePicker } from '../DatePicker';
import { NumberField } from '../NumberField';
import { Select } from '../Select';
import { TextField } from '../TextField';
import { canShow } from './cells';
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
  const [isAsWritten] = useState(() => !canShow(field.type, value, decimals));
  const common = { name, label: field.label };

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
            {
              id: 'none',
              name: t({
                comment:
                  'Choice of what an option of a choice field fills in a yes or no field with: nothing, which leaves the field as it is',
                message: 'Nothing',
              }),
            },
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
    default:
      return <TextField {...common} multiline={field.type === 'text_long'} value={value} onChange={onChange} />;
  }
}
