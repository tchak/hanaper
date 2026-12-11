import { Trans } from '@lingui/react/macro';
import {
  TextField as AriaTextField,
  type TextFieldProps as AriaTextFieldProps,
  FieldError,
  Input,
  Label,
  Text,
  TextArea,
} from 'react-aria-components';

const control =
  'rounded-field border-(length:--field-border-width) border-b-(length:--field-border-bottom-width) border-field-line bg-field px-3 py-2 text-sm text-fg outline-offset-0 outline-focus data-focused:outline-2 data-invalid:border-error';

export interface TextFieldProps extends Omit<AriaTextFieldProps, 'className' | 'children'> {
  label: string;
  description?: string;
  /** What is wrong with the value as it is being typed, shown while `isInvalid` is set. */
  errorMessage?: string;
  multiline?: boolean;
}

export function TextField({ label, description, errorMessage, multiline = false, ...props }: TextFieldProps) {
  return (
    <AriaTextField validationBehavior="aria" {...props} className="flex flex-col gap-1.5">
      <Label className="text-sm font-medium text-fg">
        {props.isRequired ? (
          label
        ) : (
          <Trans comment="Form field label, followed by a marker saying the field may be left empty">
            {label} <span className="font-normal text-fg-subtle">(optional)</span>
          </Trans>
        )}
      </Label>
      {multiline ? <TextArea rows={4} className={control} /> : <Input className={control} />}
      {description && (
        <Text slot="description" className="text-sm text-fg-subtle">
          {description}
        </Text>
      )}
      <FieldError className="text-sm text-error">{errorMessage}</FieldError>
    </AriaTextField>
  );
}
