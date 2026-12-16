import { SearchField as AriaSearchField, Input, Label } from 'react-aria-components';

interface Props {
  label: string;
  value: string;
  onChange: (value: string) => void;
}

/** A field that searches a list as it is typed in. */
export function SearchField({ label, value, onChange }: Props) {
  return (
    // Given something to do with Enter, the field keeps it from the form it is in, which it would submit.
    <AriaSearchField value={value} onChange={onChange} onSubmit={() => {}} className="flex flex-col gap-1.5">
      <Label className="text-sm font-medium text-fg">{label}</Label>
      <Input className="rounded-field border-(length:--field-border-width) border-b-(length:--field-border-bottom-width) border-field-line bg-field px-3 py-2 text-sm text-fg outline-offset-0 outline-focus data-focused:outline-2 [&::-webkit-search-cancel-button]:hidden" />
    </AriaSearchField>
  );
}
