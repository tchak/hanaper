import { useLingui } from '@lingui/react/macro';

import { DatePicker } from '../DatePicker';
import { NumberField } from '../NumberField';
import { Switch } from '../Switch';
import { TextField } from '../TextField';
import type { SchemaNode } from '../schema/types';
import { symbolOf } from '../schema/units';
import { answerKey, answerTo, type Shown } from './answers';
import { ChoiceField } from './ChoiceField';
import { useForm } from './FormContext';

/** How many decimals a decimal number keeps, as the server does. */
const DECIMALS = 3;

/** The field of a form, as the type of its node has it be answered, in the row it is in when it is repeated. */
export function AnswerField({ field, row }: { field: SchemaNode; row: string | null }) {
  const { t, i18n } = useLingui();
  const { answers, refused, invalid, isReadOnly, answer, flush } = useForm();
  const shown = answerTo(answers, field, row);
  const key = answerKey(field.id, row);
  const refusal = refused[key] ?? invalid[key];
  // The server may refuse an answer without saying why, as when it fails.
  const error =
    refusal === undefined
      ? undefined
      : refusal ||
        t({
          comment: 'Under a field of an application form, when the server refused its answer without saying why',
          message: "This answer couldn't be saved.",
        });
  const common = {
    label: field.label,
    description: field.description ?? undefined,
    isRequired: Boolean(field.required),
    isInvalid: error !== undefined,
    errorMessage: error,
  };
  const set = (next: Shown | null, options?: { isTyped?: boolean }) => answer(field, row, next, options);

  switch (field.type) {
    case 'text':
    case 'text_long': {
      const isLong = field.type === 'text_long';

      return (
        <TextField
          {...common}
          multiline={isLong}
          counted={isLong ? (field.max_length ?? null) : null}
          isReadOnly={isReadOnly}
          value={shown?.type === 'text' ? shown.value : ''}
          onChange={(text) => set(text === '' ? null : { type: 'text', value: text }, { isTyped: true })}
          onBlur={flush}
        />
      );
    }
    case 'integer':
    case 'float': {
      const isInteger = field.type === 'integer';

      return (
        <NumberField
          {...common}
          unit={field.unit ? symbolOf(i18n, field.unit) : undefined}
          formatOptions={{ maximumFractionDigits: isInteger ? 0 : DECIMALS }}
          isReadOnly={isReadOnly}
          value={shown?.type === field.type ? shown.value : null}
          onChange={(number) =>
            set(number === null ? null : { type: field.type as 'integer' | 'float', value: number })
          }
        />
      );
    }
    case 'date':
    case 'datetime': {
      const withTime = field.type === 'datetime';
      const bound = (value: SchemaNode['min']) => (typeof value === 'string' ? value : null);

      return (
        <DatePicker
          {...common}
          withTime={withTime}
          minValue={bound(field.min)}
          maxValue={bound(field.max)}
          isReadOnly={isReadOnly}
          value={shown?.type === field.type ? shown.value : null}
          // A date is typed a digit at a time, each a date of its own, as the year 0001 on the way to 1999.
          onChange={(date) =>
            set(date === null ? null : { type: field.type as 'date' | 'datetime', value: date }, { isTyped: true })
          }
          onBlur={flush}
        />
      );
    }
    case 'boolean':
      return (
        <Switch
          description={common.description}
          isRequired={common.isRequired}
          isInvalid={common.isInvalid}
          errorMessage={common.errorMessage}
          isReadOnly={isReadOnly}
          isSelected={shown?.type === 'boolean' && shown.value}
          onChange={(isSelected) => set({ type: 'boolean', value: isSelected })}
        >
          {field.label}
        </Switch>
      );
    case 'choice':
    case 'choice_list':
      return <ChoiceField field={field} row={row} shown={shown} error={error} />;
    default:
      return null;
  }
}
