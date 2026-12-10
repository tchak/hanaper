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
  'rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm text-zinc-900 outline-offset-0 outline-zinc-900 data-focused:outline-2 data-invalid:border-red-600 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 dark:outline-zinc-100 dark:data-invalid:border-red-400';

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
      <Label className="text-sm font-medium text-zinc-900 dark:text-zinc-100">
        {props.isRequired ? (
          label
        ) : (
          <Trans comment="Form field label, followed by a marker saying the field may be left empty">
            {label} <span className="font-normal text-zinc-500 dark:text-zinc-400">(optional)</span>
          </Trans>
        )}
      </Label>
      {multiline ? <TextArea rows={4} className={control} /> : <Input className={control} />}
      {description && (
        <Text slot="description" className="text-sm text-zinc-500 dark:text-zinc-400">
          {description}
        </Text>
      )}
      <FieldError className="text-sm text-red-600 dark:text-red-400">{errorMessage}</FieldError>
    </AriaTextField>
  );
}
