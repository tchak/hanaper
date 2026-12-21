import { useState } from 'react';

import { useAnswer } from '../../useAnswer';
import { SearchSelect } from '../SearchSelect';
import { useSetOptions } from './conditionWording';
import { OptionsUnavailable } from './OptionsUnavailable';
import { useSchemaEditor } from './SchemaEditorContext';
import type { ChoiceOption } from './types';

interface Props {
  label: string;
  selectionMode: 'single' | 'multiple';
  /** The choice whose options are picked from, and the option set that keeps them. */
  nodeId: string;
  setId: string;
  /** The ids of the options that are picked. */
  value: string[];
  onChange: (value: string[]) => void;
}

interface Found {
  options: ChoiceOption[];
}

/**
 * Some of the options of a choice that leaves them to an option set: there may be thousands, so the server is asked
 * for those that have what is typed, and for what the ones that are picked are called.
 */
export function OptionPicker({ label, selectionMode, nodeId, setId, value, onChange }: Props) {
  const { repositoryId } = useSchemaEditor();
  const saved = useSetOptions(setId);
  const [search, setSearch] = useState('');
  // What the options picked since the form was opened are called, which the page wasn't told.
  const [pickedNames, setPickedNames] = useState<Record<string, string>>({});
  const url = `/repositories/${repositoryId}/nodes/${nodeId}/options`;
  const searched = `${url}?${new URLSearchParams({ search })}`;

  const { answer, hasFailed } = useAnswer<Found>(searched);
  // What an earlier search found says nothing of one that failed.
  const found = (!hasFailed && answer?.data.options) || [];
  const unnamed = value.filter((id) => !(id in saved) && !(id in pickedNames));
  const asked = new URLSearchParams(unnamed.map((id) => ['ids[]', id]));
  const named = useAnswer<Found>(unnamed.length > 0 ? `${url}?${asked}` : null).answer?.data.options ?? [];

  const names = { ...saved, ...Object.fromEntries(named.map(({ id, label }) => [id, label])), ...pickedNames };

  return (
    <SearchSelect
      label={label}
      selectionMode={selectionMode}
      value={value}
      onChange={(ids, picked) => {
        // Those that were picked already may be yet to be named: only the others are sure to be told by their names.
        const added = picked.filter(({ id }) => !value.includes(id));

        setPickedNames((known) => ({ ...known, ...Object.fromEntries(added.map(({ id, name }) => [id, name])) }));
        onChange(ids);
      }}
      options={found.map(({ id, label }) => ({ id, name: label }))}
      // One that is yet to be named is told by what stands for anything that is missing.
      picked={value.map((id) => ({ id, name: names[id] ?? '…' }))}
      search={search}
      onSearchChange={setSearch}
      isSearching={!hasFailed && answer?.url !== searched}
      failure={hasFailed && <OptionsUnavailable />}
    />
  );
}
