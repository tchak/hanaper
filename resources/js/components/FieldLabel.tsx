import { Trans } from '@lingui/react/macro';

/**
 * The label of a field that is filled in, followed by a marker when it may be left empty. Only a field that says it
 * isn't required gets one: one that says nothing is a setting, which always has a value.
 */
export function FieldLabel({ label, isRequired }: { label: string; isRequired?: boolean }) {
  return isRequired === false ? (
    <Trans comment="Form field label, followed by a marker saying the field may be left empty">
      {label} <span className="font-normal text-fg-subtle">(optional)</span>
    </Trans>
  ) : (
    label
  );
}
