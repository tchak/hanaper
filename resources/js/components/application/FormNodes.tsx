import { Trans, useLingui } from '@lingui/react/macro';
import { ArrowDown, ArrowUp, Trash2 } from 'lucide-react';
import { useId, useState } from 'react';

import { Badge } from '../Badge';
import { Button } from '../Button';
import { IconButton } from '../IconButton';
import { muted } from '../styles';
import { SectionNumber } from '../schema/SectionNumber';
import type { SchemaNode } from '../schema/types';
import { AnswerField } from './AnswerField';
import { ReadOnlyField } from './ReadOnlyField';
import { answerKey, repetitionOfKey, type Row } from './answers';
import { AnswerNote, RemovedRows, RowConflicts } from './CorrectionNotes';
import { FilledNote } from './FilledNote';
import { actOnRow, landing } from './focus';
import { useForm } from './FormContext';

/** The nodes that the answers don't hide, in the row they are in when they are repeated. */
export function FormNodes({ nodes, row, depth }: { nodes: SchemaNode[]; row: string | null; depth: number }) {
  const { hidden } = useForm();

  return nodes
    .filter((node) => !hidden.has(answerKey(node.id, row)))
    .map((node) => <FormNode key={node.id} node={node} row={row} depth={depth} />);
}

function FormNode({ node, row, depth }: { node: SchemaNode; row: string | null; depth: number }) {
  switch (node.type) {
    case 'section':
      return (
        <section className="flex flex-col gap-6 border-l-2 border-line pl-4">
          <Heading node={node} row={row} depth={depth} />
          <FormNodes nodes={node.children} row={row} depth={depth + 1} />
        </section>
      );
    case 'repetition':
      return <Repetition repetition={node} depth={depth} />;
    case 'field_set':
      return <FieldSet node={node} row={row} depth={depth} />;
    case 'notice':
      return (
        <div
          role="note"
          className={`flex flex-col gap-1 rounded-box border px-4 py-3 text-sm ${
            node.level === 'warning'
              ? 'border-warning-line bg-warning-soft text-warning-soft-fg'
              : 'border-line bg-subtle text-fg'
          }`}
        >
          <p className="font-medium">{node.label}</p>
          {node.description && <p className="whitespace-pre-line">{node.description}</p>}
        </div>
      );
    default:
      return (
        <div data-field className="flex flex-col gap-2">
          {node.read_only ? <ReadOnlyField field={node} row={row} /> : <AnswerField field={node} row={row} />}
          <FilledNote field={node} row={row} />
          <AnswerNote field={node} row={row} />
        </div>
      );
  }
}

function Heading({ node, row, depth }: { node: SchemaNode; row: string | null; depth: number }) {
  const { numbers } = useForm();
  const Tag = depth === 0 ? 'h3' : 'h4';

  return (
    <header className="flex flex-col gap-1">
      <Tag className="font-medium text-fg">
        <SectionNumber number={numbers.get(answerKey(node.id, row))} />
        {node.label}
      </Tag>
      {node.description && <p className={`${muted} whitespace-pre-line`}>{node.description}</p>}
    </header>
  );
}

/** A few fields that go together. Its title is told ahead of them, rather than being a heading of the page. */
function FieldSet({ node, row, depth }: { node: SchemaNode; row: string | null; depth: number }) {
  const description = useId();

  return (
    <fieldset
      aria-describedby={node.description ? description : undefined}
      className="flex min-w-0 flex-col gap-6 rounded-control border border-line px-4 pt-2 pb-4"
    >
      <legend className="-ml-1 px-1 font-medium text-fg">{node.label}</legend>
      {node.description && (
        <p id={description} className={`${muted} whitespace-pre-line`}>
          {node.description}
        </p>
      )}
      <FormNodes nodes={node.children} row={row} depth={depth} />
    </fieldset>
  );
}

/** The rows of a repetition, each with the fields it repeats, which the applicant adds, moves and removes. */
function Repetition({ repetition, depth }: { repetition: SchemaNode; depth: number }) {
  const { t } = useLingui();
  const { answers, correction, refused, isReadOnly, maxRows, addRow, moveRow, removeRow, restoreRow } = useForm();
  const rows = answers.rows[repetition.id] ?? [];
  const refusal = refused[repetition.id];
  const changeRefusal = Object.entries(refused).find(([key]) => repetitionOfKey(key) === repetition.id)?.[1];
  const count = rows.length;
  const id = useId();
  const inMain = new Set(correction?.main.rows[repetition.id]?.map((row) => row.key));
  const [lastRemoved, setLastRemoved] = useState<string | null>(null);
  // The row last removed, which can be put back until another is added or removed.
  const [removed, setRemoved] = useState<{ row: Row; number: number } | null>(null);

  return (
    <section data-repetition tabIndex={-1} className={`flex flex-col gap-4 ${landing}`}>
      <Heading node={repetition} row={null} depth={depth} />
      <RowConflicts repetition={repetition} />
      {rows.map((row, index) => {
        const number = index + 1;
        const heading = `${id}-${row.key}`;

        return (
          <div
            key={row.key}
            role="group"
            aria-labelledby={heading}
            data-row={row.key}
            tabIndex={-1}
            className={`flex flex-col gap-6 rounded-control border border-line p-4 ${landing}`}
          >
            <div className="flex items-center justify-between gap-2">
              <span className="flex items-center gap-2">
                <span id={heading} className="text-sm font-medium text-fg-muted">
                  <Trans comment="Heading of one of the entries of a repeated group of fields, such as one child of a list of children">
                    Entry {number} of {count}
                  </Trans>
                </span>
                {correction && !inMain.has(row.key) && (
                  <Badge tone="info">
                    <Trans
                      context="entry"
                      comment="Marks an entry of a repeated group of fields that the user's corrections add"
                    >
                      Added
                    </Trans>
                  </Badge>
                )}
              </span>
              {!isReadOnly && (
                <div className="flex gap-1">
                  <IconButton
                    label={t({
                      comment: 'Button that moves an entry of a repeated group of fields up',
                      message: 'Move up',
                    })}
                    isDisabled={index === 0}
                    onPress={() => moveRow(repetition, index, -1)}
                  >
                    <ArrowUp aria-hidden className="size-4" />
                  </IconButton>
                  <IconButton
                    label={t({
                      comment: 'Button that moves an entry of a repeated group of fields down',
                      message: 'Move down',
                    })}
                    isDisabled={index === rows.length - 1}
                    onPress={() => moveRow(repetition, index, 1)}
                  >
                    <ArrowDown aria-hidden className="size-4" />
                  </IconButton>
                  <IconButton
                    label={t({
                      comment: 'Button that removes an entry of a repeated group of fields',
                      message: 'Remove',
                    })}
                    tooltip={t({
                      comment: 'Tooltip of the button that removes an entry of a repeated group of fields, as entry 2',
                      message: `Remove entry ${number}`,
                    })}
                    onPress={() => {
                      removeRow(repetition, row.key);
                      setLastRemoved(row.key);
                      // One the latest version has is put back from there.
                      setRemoved(inMain.has(row.key) ? null : { row, number });
                    }}
                  >
                    <Trash2 aria-hidden className="size-4" />
                  </IconButton>
                </div>
              )}
            </div>
            <FormNodes nodes={repetition.children} row={row.key} depth={depth + 1} />
          </div>
        );
      })}
      {count === 0 && (
        <p className={muted}>
          <Trans comment="Under the heading of a repeated group of fields, such as children, while it has no entry">
            No entries yet.
          </Trans>
        </p>
      )}
      <RemovedRows repetition={repetition} lastRemoved={lastRemoved} />
      {removed && !isReadOnly && (
        // Another for each entry, for its button to get the focus again.
        <div key={removed.row.key} className="flex flex-wrap items-center gap-3">
          <p id={`${id}-removed`} className={muted}>
            <Trans comment="Under a repeated group of fields, once one of its entries was removed, as entry 2; followed by a button that puts it back">
              Entry {removed.number} removed.
            </Trans>
          </p>
          <Button
            variant="secondary"
            // The button that removed the entry went with it.
            autoFocus
            aria-describedby={`${id}-removed`}
            onPress={(event) =>
              actOnRow(event, removed.row.key, () => {
                restoreRow(repetition, removed.row);
                setRemoved(null);
              })
            }
          >
            <Trans comment="Button that puts back the entry of a repeated group of fields that was just removed">
              Undo
            </Trans>
          </Button>
        </div>
      )}
      {!isReadOnly && (
        <div className="flex flex-wrap items-center gap-3">
          <Button
            variant="secondary"
            isDisabled={count >= maxRows}
            onPress={() => {
              setRemoved(null);
              addRow(repetition);
            }}
          >
            <Trans comment="Button under a repeated group of fields, such as children, that adds one more entry">
              Add an entry
            </Trans>
          </Button>
          {count >= maxRows && (
            <p className={muted}>
              <Trans comment="Next to the disabled button that adds an entry to a repeated group of fields, once it is full">
                No more than {maxRows} entries can be added.
              </Trans>
            </p>
          )}
        </div>
      )}
      {refusal !== undefined && (
        <p role="alert" className="text-sm text-error">
          {refusal || (
            <Trans comment="Under a repeated group of fields, when the server refused the entry just added without saying why">
              The entry couldn't be added.
            </Trans>
          )}
        </p>
      )}
      {changeRefusal !== undefined && (
        <p role="alert" className="text-sm text-error">
          {changeRefusal && `${changeRefusal} `}
          <Trans comment="Under a repeated group of fields, when the server refused to remove, move or put back one of its entries; it may follow why">
            Your last change to these entries couldn't be saved. Reload the page to see them as they are.
          </Trans>
        </p>
      )}
    </section>
  );
}
