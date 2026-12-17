import { Plural, Trans, useLingui } from '@lingui/react/macro';
import { Trash2, Undo2 } from 'lucide-react';
import { useState } from 'react';

import { useAnswer } from '../../useAnswer';
import { Button } from '../Button';
import { IconButton } from '../IconButton';
import { PageButtons } from '../Pagination';
import { SearchField } from '../SearchField';
import { muted } from '../styles';
import { TextField } from '../TextField';
import { OptionRefusals } from './OptionRefusals';
import { useSchemaEditor } from './SchemaEditorContext';
import {
  changedOptionsOf,
  hasSetEdits,
  noSetEdits,
  refusalsOutOfSight,
  type SetEdits,
  withOption,
  withRemoved,
  writtenOf,
} from './setEdits';
import type { ChoiceOption } from './types';

interface Props {
  /** The choice whose options an option set keeps. */
  nodeId: string;
  edits: SetEdits;
  onChange: (edits: SetEdits) => void;
  /** What the server refused: of the edits as a whole under `options`, and of an option that changes under its place. */
  errors: Record<string, string>;
}

/** Some of the options of a choice, as the server tells them a page at a time, and how many there are in all. */
interface OptionPage {
  options: ChoiceOption[];
  total: number;
  per_page: number;
}

/**
 * The options an option set keeps for a choice, a page at a time, to give one another label or another value, or to
 * remove it. There may be thousands: the one to change is searched for. Nothing changes until the choice is saved.
 */
export function SetOptionsEditor({ nodeId, edits, onChange, errors }: Props) {
  const { t } = useLingui();
  const { repositoryId } = useSchemaEditor();
  const [search, setSearch] = useState('');
  const [page, setPage] = useState(1);
  const asked = new URLSearchParams({ page: String(page), search });
  const { answer, hasFailed } = useAnswer<OptionPage>(`/repositories/${repositoryId}/nodes/${nodeId}/options?${asked}`);
  const found = answer?.data;
  // The fields of an option that changes are named after its place among those that are sent.
  const sent = changedOptionsOf(edits).map(({ id }) => id);
  const changed = sent.length;
  const removed = edits.removed.length;

  return (
    <fieldset className="flex flex-col gap-3">
      <legend className="sr-only">
        <Trans comment="Heading above the list of options applicants pick from in a choice field of a form">
          Options
        </Trans>
      </legend>
      <SearchField
        label={t({
          comment: 'Label of the field that searches the many options of a choice field, to change or remove one',
          message: 'Search the options',
        })}
        value={search}
        onChange={(text) => {
          setSearch(text);
          setPage(1);
        }}
      />
      {errors.options && (
        <p role="alert" className="text-sm text-error">
          {errors.options}
        </p>
      )}
      <OptionRefusals refusals={refusalsOutOfSight(edits, errors, (!hasFailed && found?.options) || [])} />
      {hasFailed ? (
        <p role="alert" className="text-sm text-error">
          <Trans comment="Shown in place of the options of a choice field when they couldn't be fetched, as when the connection is lost">
            The options couldn't be loaded. Check your connection, then search again.
          </Trans>
        </p>
      ) : found === undefined ? (
        <p className={muted}>
          <Trans comment="Shown in place of the options of a choice field while they are fetched">
            Loading the options…
          </Trans>
        </p>
      ) : found.options.length === 0 ? (
        <p className={muted}>
          <Trans comment="Shown in a long list of options to pick from, when none has what was searched for">
            No option found.
          </Trans>
        </p>
      ) : (
        found.options.map((option) => {
          const written = writtenOf(edits, option);
          const isRemoved = edits.removed.includes(option.id);
          const place = sent.indexOf(option.id);
          const { label } = option;

          return (
            <div
              key={option.id}
              className={`flex items-end gap-2 rounded-box border border-line p-3 ${isRemoved ? 'opacity-60' : ''}`}
            >
              <div className="grid grow grid-cols-2 gap-3">
                <TextField
                  name={place === -1 ? undefined : `changed_options.${place}.label`}
                  label={t({
                    comment: 'Label of the field for what applicants read for an option of a choice field',
                    message: 'Label',
                  })}
                  value={written.label}
                  onChange={(label) => onChange(withOption(edits, option, { label }))}
                  isDisabled={isRemoved}
                  isRequired
                />
                <TextField
                  name={place === -1 ? undefined : `changed_options.${place}.value`}
                  label={t({
                    comment:
                      'Label of the field for what an option of a choice field is known by outside the form, such as a code',
                    message: 'Value',
                  })}
                  value={written.value}
                  onChange={(value) => onChange(withOption(edits, option, { value }))}
                  isDisabled={isRemoved}
                />
              </div>
              {isRemoved ? (
                <IconButton
                  onPress={() => onChange(withRemoved(edits, option.id, false))}
                  label={t({
                    comment:
                      'Accessible name of the button that keeps an option of a choice field that was about to be removed; {label} is what the option is called',
                    message: `Keep ${label}`,
                  })}
                  tooltip={t({
                    comment:
                      'Tooltip of the button that keeps an option of a choice field that was about to be removed',
                    message: 'Keep',
                  })}
                >
                  <Undo2 className="size-4" />
                </IconButton>
              ) : (
                <IconButton
                  onPress={() => onChange(withRemoved(edits, option.id, true))}
                  label={t({
                    comment:
                      'Accessible name of the button that removes an option of a choice field; {label} is what the option is called',
                    message: `Remove ${label}`,
                  })}
                  tooltip={t({
                    comment: 'Tooltip of the button that removes an option of a choice field',
                    message: 'Remove',
                  })}
                >
                  <Trash2 className="size-4" />
                </IconButton>
              )}
            </div>
          );
        })
      )}
      {found && <PageButtons current={page} last={Math.ceil(found.total / found.per_page)} onChange={setPage} />}
      {hasSetEdits(edits) && (
        <div className="flex flex-col items-start gap-2">
          <p className={muted}>
            <Plural
              value={changed}
              one="# option changed"
              other="# options changed"
              comment="How many options of a choice field were given another label or value in its form, which is yet to be saved; followed by how many were removed"
            />
            {' · '}
            <Plural
              value={removed}
              one="# removed"
              other="# removed"
              comment="How many options of a choice field were removed in its form, which is yet to be saved; follows how many options were changed"
            />
            {'. '}
            <Trans>The options change once the element is saved.</Trans>
          </p>
          <Button variant="secondary" onPress={() => onChange(noSetEdits)}>
            <Trans comment="Button that gives up what was changed and removed of the options of a choice field, before the field is saved">
              Discard the changes
            </Trans>
          </Button>
        </div>
      )}
    </fieldset>
  );
}
