import { Plural, Trans, useLingui } from '@lingui/react/macro';
import {
  TextField as AriaTextField,
  type TextFieldProps as AriaTextFieldProps,
  FieldError,
  Input,
  Label,
  Text,
  TextArea,
} from 'react-aria-components';

import { trimmed } from '../text';
import { FieldLabel } from './FieldLabel';

const control =
  'rounded-field border-(length:--field-border-width) border-b-(length:--field-border-bottom-width) border-field-line bg-field px-3 py-2 text-sm text-fg outline-offset-0 outline-focus data-focused:outline-2 data-invalid:border-error';

export interface TextFieldProps extends Omit<AriaTextFieldProps, 'className' | 'children'> {
  label: string;
  description?: string;
  /** What is wrong with the value as it is being typed, shown while `isInvalid` is set. */
  errorMessage?: string;
  multiline?: boolean;
  /** How many characters the value can have, which are counted under the field as it is typed. */
  counted?: number | null;
}

export function TextField({
  label,
  description,
  errorMessage,
  multiline = false,
  counted = null,
  ...props
}: TextFieldProps) {
  return (
    <AriaTextField validationBehavior="aria" {...props} className="flex flex-col gap-1.5">
      <Label className="text-sm font-medium text-fg">
        <FieldLabel label={label} isRequired={Boolean(props.isRequired)} />
      </Label>
      {multiline ? <TextArea rows={4} className={control} /> : <Input className={control} />}
      {(description || counted !== null) && (
        <Text slot="description" className={description ? 'text-sm text-fg-subtle' : 'sr-only'}>
          {description}
          {counted !== null && (
            <span className="sr-only">
              {' '}
              <Plural
                comment="Said by screen readers about a text field: how many characters it can have"
                value={counted}
                one="# character at most."
                other="# characters at most."
              />
            </span>
          )}
        </Text>
      )}
      {counted !== null && <Count value={props.value ?? ''} most={counted} />}
      <FieldError className="text-sm text-error">{errorMessage}</FieldError>
    </AriaTextField>
  );
}

/**
 * How many characters there are of how many there can be. They are counted as the server counts them, a character
 * for each code point, without the spaces around them: an emoji is one, which is two to `String.length`.
 */
function Count({ value, most }: { value: string; most: number }) {
  const { i18n } = useLingui();
  const count = Array.from(trimmed(value)).length;
  const [typed, limit] = [i18n.number(count), i18n.number(most)];

  return (
    <span className={`self-end text-xs tabular-nums ${count > most ? 'text-error' : 'text-fg-subtle'}`}>
      <Trans comment="Under a text field: how many characters were typed, of how many it can have, as in 120 / 1,000">
        {typed} / {limit}
      </Trans>
    </span>
  );
}
