import {
  NumberField as AriaNumberField,
  type NumberFieldProps as AriaNumberFieldProps,
  FieldError,
  Group,
  Input,
  Label,
  Text,
} from 'react-aria-components';

import { FieldLabel } from './FieldLabel';

export interface NumberFieldProps extends Omit<AriaNumberFieldProps, 'className' | 'children' | 'value' | 'onChange'> {
  label: string;
  description?: string;
  /** What is wrong with the value, shown while `isInvalid` is set. */
  errorMessage?: string;
  /** What the number is counted in, shown after it: `cm`. */
  unit?: string;
  /** None while the field is empty. */
  value: number | null;
  onChange: (value: number | null) => void;
}

export function NumberField({ label, description, errorMessage, unit, value, onChange, ...props }: NumberFieldProps) {
  return (
    <AriaNumberField
      validationBehavior="aria"
      // Scrolling the page with the pointer over the field would change the number.
      isWheelDisabled
      {...props}
      value={value ?? Number.NaN}
      onChange={(number) => onChange(Number.isNaN(number) ? null : number)}
      className="flex flex-col gap-1.5"
    >
      <Label className="text-sm font-medium text-fg">
        <FieldLabel label={label} isRequired={Boolean(props.isRequired)} />
        {unit && <span className="sr-only"> ({unit})</span>}
      </Label>
      <Group className="flex items-center rounded-field border-(length:--field-border-width) border-b-(length:--field-border-bottom-width) border-field-line bg-field outline-offset-0 outline-focus data-focus-within:outline-2 data-invalid:border-error">
        <Input className="min-w-0 flex-1 rounded-field bg-transparent px-3 py-2 text-sm text-fg outline-none" />
        {unit && (
          <span aria-hidden className="shrink-0 pr-3 text-sm text-fg-subtle">
            {unit}
          </span>
        )}
      </Group>
      {description && (
        <Text slot="description" className="text-sm text-fg-subtle">
          {description}
        </Text>
      )}
      <FieldError className="text-sm text-error">{errorMessage}</FieldError>
    </AriaNumberField>
  );
}
