import { Trans, useLingui } from '@lingui/react/macro';
import { ArrowDown, ArrowUp, Trash2 } from 'lucide-react';

import { Button } from '../Button';
import { IconButton } from '../IconButton';
import { TextField } from '../TextField';
import { CellField } from './CellField';
import { withCell } from './cells';
import { blankOption, nextKey, type OptionRow } from './nodeForm';
import { useSchema } from './SchemaEditorContext';
import type { SchemaNode } from './types';
import { useMoveFocus } from './useMoveFocus';
import { useRemovalFocus } from './useRemovalFocus';

interface Props {
  value: OptionRow[];
  /** Takes the options as they were edited and, when only one of them was, its place. */
  onChange: (value: OptionRow[], edited?: number) => void;
  /** The fields that picking an option fills in, by their ids. */
  filled: string[];
  /** How many options a choice lists itself. */
  max: number;
  /** What the server refused of the options as a whole. */
  error: string | undefined;
}

/** The options applicants pick from in a choice. */
export function OptionsEditor({ value, onChange, filled, max, error }: Props) {
  const { byId } = useSchema();
  const fields = filled.flatMap((id) => byId.get(id) ?? []);
  const list = useRemovalFocus(value.map((option) => option.key));

  function setOption(index: number, changes: Partial<OptionRow>) {
    onChange(
      value.map((option, at) => (at === index ? { ...option, ...changes } : option)),
      index,
    );
  }

  function swapOptions(index: number, other: number) {
    const options = [...value];
    [options[index], options[other]] = [options[other], options[index]];
    onChange(options);
  }

  return (
    <fieldset className="flex flex-col gap-3">
      <legend className="sr-only">
        <Trans comment="Heading above the list of options applicants pick from in a choice field of a form">
          Options
        </Trans>
      </legend>
      {error && (
        <p role="alert" className="text-sm text-error">
          {error}
        </p>
      )}
      <div ref={list} className="flex flex-col gap-3">
        {value.map((option, index) => (
          <OptionFields
            key={option.key}
            option={option}
            fields={fields}
            index={index}
            previous={value[index - 1]?.key ?? null}
            next={value[index + 1]?.key ?? null}
            onChange={(changes) => setOption(index, changes)}
            onMove={(by) => swapOptions(index, index + by)}
            onRemove={() => onChange(value.filter((_, at) => at !== index))}
          />
        ))}
        <Button
          variant="secondary"
          className="self-start"
          isDisabled={value.length >= max}
          onPress={() => onChange([...value, blankOption(nextKey(value))])}
        >
          <Trans comment="Button that adds an option to the list applicants pick from in a choice field">
            Add option
          </Trans>
        </Button>
      </div>
    </fieldset>
  );
}

interface OptionProps {
  option: OptionRow;
  /** The fields it fills in. */
  fields: SchemaNode[];
  /** Its place in the list, from 0. */
  index: number;
  /** The keys of the options around it. */
  previous: number | null;
  next: number | null;
  onChange: (changes: Partial<OptionRow>) => void;
  onMove: (by: -1 | 1) => void;
  onRemove: () => void;
}

function OptionFields({ option, fields, index, previous, next, onChange, onMove, onRemove }: OptionProps) {
  const { t } = useLingui();
  const { back, forth, moved } = useMoveFocus(previous, next);
  const position = index + 1;

  function move(by: -1 | 1) {
    moved();
    onMove(by);
  }

  return (
    <div className="flex flex-col gap-2 rounded-box border border-line p-3">
      <div className="grid grid-cols-2 gap-3">
        <TextField
          name={`options.${index}.label`}
          label={t({
            comment: 'Label of the field for what applicants read for an option of a choice field',
            message: 'Label',
          })}
          value={option.label}
          onChange={(label) => onChange({ label })}
          isRequired
        />
        <TextField
          name={`options.${index}.value`}
          label={t({
            comment:
              'Label of the field for what an option of a choice field is known by outside the form, such as a code',
            message: 'Value',
          })}
          value={option.value}
          onChange={(value) => onChange({ value })}
        />
        {fields.map((field) => (
          <div key={field.id} className={field.type === 'text_long' ? 'col-span-2' : 'min-w-0'}>
            <CellField
              name={`options.${index}.cells.${field.id}`}
              field={field}
              value={option.cells[field.id] ?? ''}
              onChange={(cell) => onChange({ cells: withCell(option.cells, field.id, cell) })}
            />
          </div>
        ))}
      </div>
      <div className="flex justify-end gap-1">
        <IconButton
          ref={back}
          isDisabled={previous === null}
          onPress={() => move(-1)}
          label={t({
            comment:
              'Accessible name of the button that moves an option of a choice field before the previous one; {position} is its place in the list',
            message: `Move option ${position} up`,
          })}
          tooltip={t({
            comment: 'Tooltip of the button that moves an option of a choice field before the previous one',
            message: 'Move up',
          })}
        >
          <ArrowUp className="size-4" />
        </IconButton>
        <IconButton
          ref={forth}
          isDisabled={next === null}
          onPress={() => move(1)}
          label={t({
            comment:
              'Accessible name of the button that moves an option of a choice field after the next one; {position} is its place in the list',
            message: `Move option ${position} down`,
          })}
          tooltip={t({
            comment: 'Tooltip of the button that moves an option of a choice field after the next one',
            message: 'Move down',
          })}
        >
          <ArrowDown className="size-4" />
        </IconButton>
        <IconButton
          onPress={onRemove}
          label={t({
            comment:
              'Accessible name of the button that removes an option of a choice field; {position} is its place in the list',
            message: `Remove option ${position}`,
          })}
          tooltip={t({
            comment: 'Tooltip of the button that removes an option of a choice field',
            message: 'Remove',
          })}
        >
          <Trash2 className="size-4" />
        </IconButton>
      </div>
    </div>
  );
}
