import { useState } from 'react';

import { useAnswer } from '../../useAnswer';
import { SearchSelect } from '../SearchSelect';
import { Select } from '../Select';
import { cellNaming, nameable, namedBy } from './cells';
import { OptionsUnavailable } from './OptionsUnavailable';
import { useSchemaEditor } from './SchemaEditorContext';
import type { ChoiceOption, SchemaNode } from './types';

interface Props {
  name: string;
  /** The choice that the option fills in. */
  field: SchemaNode;
  /** What names the option it fills it in with, as a cell has it. Blank, it has nothing for it. */
  value: string;
  onChange: (value: string) => void;
  /** What having nothing for the choice is called. */
  nothing: string;
}

interface Found {
  options: ChoiceOption[];
}

/** What stands for having nothing for the choice among the options, whose own keys all start with `cell:`. */
const none = 'none';
const keyOf = (cell: string) => `cell:${cell.trim()}`;

/**
 * The option of another choice that an option fills that choice in with. A cell keeps its value, or else its label:
 * what names it wherever the options of the choice are kept.
 */
export function OptionCell(props: Props) {
  const { field } = props;

  return field.options?.source === 'option_set' ? (
    <SetOptionCell {...props} />
  ) : (
    <ListedOptionCell {...props} options={nameable(field.options?.items ?? [])} />
  );
}

function ListedOptionCell({ name, field, value, onChange, nothing, options }: Props & { options: ChoiceOption[] }) {
  const named = namedBy(options, value);

  return (
    <Select
      name={name}
      label={field.label}
      selectedKey={named ? keyOf(cellNaming(named)) : none}
      onSelectionChange={(key) => onChange(key === none ? '' : String(key).slice(keyOf('').length))}
      options={[
        { id: none, name: nothing },
        ...options.map((option) => ({ id: keyOf(cellNaming(option)), name: option.label })),
      ]}
    />
  );
}

/**
 * As `OptionPicker`, for options that are kept by what names them rather than by their ids: there may be thousands,
 * so the server is asked for those that have what is typed, and for what the one a cell names is called.
 */
function SetOptionCell({ name, field, value, onChange, nothing }: Props) {
  const { repositoryId } = useSchemaEditor();
  const [search, setSearch] = useState('');
  // What the options picked since the form was opened are called, by what names them.
  const [pickedNames, setPickedNames] = useState<ReadonlyMap<string, string>>(new Map());
  const cell = value.trim();
  const url = `/repositories/${repositoryId}/nodes/${field.id}/options`;
  const searched = `${url}?${new URLSearchParams({ search })}`;

  const { answer, hasFailed } = useAnswer<Found>(searched);
  // What an earlier search found says nothing of one that failed.
  const found = (!hasFailed && answer?.data.options) || [];
  const isNamed = cell === '' || pickedNames.has(cell);
  const asked = isNamed ? null : `${url}?${new URLSearchParams([['named[]', cell]])}`;
  const named = useAnswer<Found>(asked).answer?.data.options ?? [];
  // One that names no option, or none that is known yet, is told as it is written.
  const called = pickedNames.get(cell) ?? namedBy(named, cell)?.label ?? cell;
  const options = nameable(found).map((option) => ({ id: keyOf(cellNaming(option)), name: option.label }));
  const nothingPicked = { id: none, name: nothing };

  return (
    <SearchSelect
      name={name}
      label={field.label}
      selectionMode="single"
      value={[cell === '' ? none : keyOf(cell)]}
      onChange={([key = none], [picked]) => {
        const written = key === none ? '' : key.slice(keyOf('').length);

        if (written !== '' && picked) setPickedNames((known) => new Map(known).set(written, picked.name));
        onChange(written);
      }}
      // Nothing is a search away from any option, rather than one of those a search finds.
      options={search === '' ? [nothingPicked, ...options] : options}
      picked={[cell === '' ? nothingPicked : { id: keyOf(cell), name: called }]}
      search={search}
      onSearchChange={setSearch}
      isSearching={!hasFailed && answer?.url !== searched}
      failure={hasFailed && <OptionsUnavailable />}
    />
  );
}
