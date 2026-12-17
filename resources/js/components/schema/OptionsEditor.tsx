import { Trans, useLingui } from '@lingui/react/macro';
import { ArrowDown, ArrowUp, Trash2 } from 'lucide-react';

import { Button } from '../Button';
import { IconButton } from '../IconButton';
import { TextField } from '../TextField';
import { blankOption, nextKey, type OptionRow } from './nodeForm';

interface Props {
  value: OptionRow[];
  /** Takes the options as they were edited and, when only one of them was, its place. */
  onChange: (value: OptionRow[], edited?: number) => void;
  /** How many options a choice lists itself. */
  max: number;
  /** What the server refused of the options as a whole. */
  error: string | undefined;
}

/** The options applicants pick from in a choice. */
export function OptionsEditor({ value, onChange, max, error }: Props) {
  const { t } = useLingui();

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
      {error && <p className="text-sm text-error">{error}</p>}
      {value.map((option, index) => {
        const position = index + 1;

        return (
          <div key={option.key} className="flex flex-col gap-2 rounded-box border border-line p-3">
            <div className="grid grid-cols-2 gap-3">
              <TextField
                name={`options.${index}.label`}
                label={t({
                  comment: 'Label of the field for what applicants read for an option of a choice field',
                  message: 'Label',
                })}
                value={option.label}
                onChange={(label) => setOption(index, { label })}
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
                onChange={(next) => setOption(index, { value: next })}
              />
            </div>
            <div className="flex justify-end gap-1">
              <IconButton
                isDisabled={index === 0}
                onPress={() => swapOptions(index, index - 1)}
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
                isDisabled={index === value.length - 1}
                onPress={() => swapOptions(index, index + 1)}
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
                onPress={() => onChange(value.filter((_, at) => at !== index))}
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
      })}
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
    </fieldset>
  );
}
