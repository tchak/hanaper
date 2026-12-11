import { Trans } from '@lingui/react/macro';
import {
  NumberField as AriaNumberField,
  type NumberFieldProps as AriaNumberFieldProps,
  FieldError,
  Input,
  Label,
  Text,
} from 'react-aria-components';

export interface NumberFieldProps extends Omit<AriaNumberFieldProps, 'className' | 'children' | 'value' | 'onChange'> {
  label: string;
  description?: string;
  /** None while the field is empty. */
  value: number | null;
  onChange: (value: number | null) => void;
}

export function NumberField({ label, description, value, onChange, ...props }: NumberFieldProps) {
  return (
    <AriaNumberField
      validationBehavior="aria"
      {...props}
      value={value ?? Number.NaN}
      onChange={(number) => onChange(Number.isNaN(number) ? null : number)}
      className="flex flex-col gap-1.5"
    >
      <Label className="text-sm font-medium text-fg">
        {props.isRequired ? (
          label
        ) : (
          <Trans comment="Form field label, followed by a marker saying the field may be left empty">
            {label} <span className="font-normal text-fg-subtle">(optional)</span>
          </Trans>
        )}
      </Label>
      <Input className="rounded-field border-(length:--field-border-width) border-b-(length:--field-border-bottom-width) border-field-line bg-field px-3 py-2 text-sm text-fg outline-offset-0 outline-focus data-focused:outline-2 data-invalid:border-error" />
      {description && (
        <Text slot="description" className="text-sm text-fg-subtle">
          {description}
        </Text>
      )}
      <FieldError className="text-sm text-error" />
    </AriaNumberField>
  );
}
