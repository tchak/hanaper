import { Trans, useLingui } from '@lingui/react/macro';
import { useState } from 'react';

import { folded } from '../../text';
import { useAnswer } from '../../useAnswer';
import { Button } from '../Button';
import { Checkbox, CheckboxGroup } from '../CheckboxGroup';
import { Radio, RadioGroup } from '../RadioGroup';
import { SearchSelect } from '../SearchSelect';
import { OptionsUnavailable } from '../schema/OptionsUnavailable';
import type { ChoiceOption, SchemaNode } from '../schema/types';
import type { Shown } from './answers';
import { actOnField } from './focus';
import { useForm } from './FormContext';

interface Props {
  field: SchemaNode;
  row: string | null;
  shown: Shown | null;
  error?: string;
}

/**
 * One of the options of a choice, or several of a list of them. A few are shown whole, each with a radio or a
 * checkbox; more are searched as the applicant types: among those the page has, or those the server finds when an
 * option set keeps them.
 */
export function ChoiceField({ field, row, shown, error }: Props) {
  const { listed, fewOptions, isReadOnly, answer } = useForm();
  const isList = field.type === 'choice_list';
  const options = field.options?.source === 'inline' ? field.options.items : (listed[field.id] ?? null);
  const picked = shown?.type === 'choice' ? [shown.value] : shown?.type === 'choice_list' ? shown.value : [];
  const common = {
    label: field.label,
    description: field.description ?? undefined,
    isRequired: Boolean(field.required),
    isDisabled: isReadOnly,
    isInvalid: Boolean(error),
    errorMessage: error,
  };

  function pick(chosen: ChoiceOption[]) {
    const [first] = chosen;
    const next: Shown | null =
      chosen.length === 0 ? null : isList ? { type: 'choice_list', value: chosen } : { type: 'choice', value: first };

    answer(field, row, next);
  }

  // What was picked before a publication took it off the form, which the server doesn't take again.
  const gone = options === null ? [] : picked.filter(({ id }) => !options.some((option) => option.id === id));
  const isGone = ({ id }: ChoiceOption) => gone.some((option) => option.id === id);
  // A list goes in the order of its options, as the server keeps it.
  const inOrder = (ids: string[], among: ChoiceOption[]) => among.filter((option) => ids.includes(option.id));
  const clear = !isList && !field.required && picked.length > 0 && !isReadOnly && (
    <Button variant="secondary" className="self-start" onPress={(event) => actOnField(event, () => pick([]))}>
      <Trans comment="Button under a choice that may be left unanswered, which takes back the option that was picked">
        Clear
      </Trans>
    </Button>
  );

  if (options !== null && options.length <= fewOptions) {
    const offered = [...options, ...gone];

    return isList ? (
      <CheckboxGroup
        {...common}
        value={picked.map((option) => option.id)}
        onChange={(ids) => pick(inOrder(ids, options))}
      >
        {offered.map((option) => (
          <Checkbox key={option.id} value={option.id}>
            <OptionName option={option} isGone={isGone(option)} />
          </Checkbox>
        ))}
      </CheckboxGroup>
    ) : (
      <div className="flex flex-col gap-2">
        <RadioGroup {...common} value={picked[0]?.id ?? null} onChange={(id) => pick(inOrder([id], options))}>
          {offered.map((option) => (
            <Radio key={option.id} value={option.id}>
              <OptionName option={option} isGone={isGone(option)} />
            </Radio>
          ))}
        </RadioGroup>
        {clear}
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-2">
      <SearchedChoice {...common} field={field} options={options} picked={picked} isGone={isGone} onPick={pick} />
      {clear}
    </div>
  );
}

function OptionName({ option: { label }, isGone }: { option: ChoiceOption; isGone: boolean }) {
  if (!isGone) return label;

  return (
    <Trans comment="An option an applicant picked, {label}, that was taken off the form since">
      {label} (no longer offered)
    </Trans>
  );
}

interface SearchedProps {
  field: SchemaNode;
  /** All the options, when the page has them; none when the server is to be searched. */
  options: ChoiceOption[] | null;
  picked: ChoiceOption[];
  /** Whether the option was picked, and is no longer one. */
  isGone: (option: ChoiceOption) => boolean;
  onPick: (picked: ChoiceOption[]) => void;
  label: string;
  description?: string;
  isRequired: boolean;
  isDisabled: boolean;
  isInvalid: boolean;
  errorMessage?: string;
}

function SearchedChoice({ field, options, picked, isGone, onPick, ...props }: SearchedProps) {
  const { path } = useForm();
  const { t, i18n } = useLingui();
  const [search, setSearch] = useState('');
  const url = `${path}/fields/${field.id}/options?${new URLSearchParams({ search })}`;
  const { answer, hasFailed } = useAnswer<{ options: ChoiceOption[] }>(options === null ? url : null);
  const found =
    options === null
      ? (!hasFailed && answer?.data.options) || []
      : options.filter((option) => folded(option.label, i18n.locale).includes(folded(search.trim(), i18n.locale)));
  const named = (option: ChoiceOption) => {
    const { id, label } = option;
    const name = isGone(option)
      ? t({
          comment: 'An option an applicant picked, {label}, that was taken off the form since',
          message: `${label} (no longer offered)`,
        })
      : label;

    return { id, name };
  };

  return (
    <SearchSelect
      {...props}
      selectionMode={field.type === 'choice_list' ? 'multiple' : 'single'}
      value={picked.map((option) => option.id)}
      onChange={(ids, added) => {
        const known = new Map(picked.map((option) => [option.id, option]));
        for (const { id, name } of added) known.set(id, { id, label: name, value: null });

        onPick(ids.flatMap((id) => known.get(id) ?? []).filter((option) => !isGone(option)));
      }}
      options={found.map(named)}
      picked={picked.map(named)}
      search={search}
      onSearchChange={setSearch}
      isSearching={options === null && !hasFailed && answer?.url !== url}
      failure={hasFailed && <OptionsUnavailable />}
    />
  );
}
