import { SearchField as AriaSearchField, Input, Label } from 'react-aria-components';
import { fieldBox } from './styles';

interface Props {
  label: string;
  value: string;
  onChange: (value: string) => void;
  /** What Enter does, for a list that is only searched once asked. */
  onSubmit?: (value: string) => void;
}

/** A field that searches a list as it is typed in, or once Enter is pressed when it is given an `onSubmit`. */
export function SearchField({ label, value, onChange, onSubmit = () => {} }: Props) {
  return (
    // Given something to do with Enter, the field keeps it from the form it is in, which it would submit.
    <AriaSearchField value={value} onChange={onChange} onSubmit={onSubmit} className="flex flex-col gap-1.5">
      <Label className="text-sm font-medium text-fg">{label}</Label>
      <Input
        className={`${fieldBox} px-3 py-2 text-sm text-fg data-focused:outline-2 [&::-webkit-search-cancel-button]:hidden`}
      />
    </AriaSearchField>
  );
}
