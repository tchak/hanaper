import { router } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { ArrowDown, ArrowUp, Trash2 } from 'lucide-react';
import { useEffect, useId, useMemo, useSyncExternalStore } from 'react';

import { Button } from '../Button';
import { IconButton } from '../IconButton';
import { muted } from '../styles';
import type { ChoiceOption, SchemaNode } from '../schema/types';
import { AnswerField } from './AnswerField';
import { answerKey, type SentAnswers } from './answers';
import { FormContext, type FormContextValue, useForm } from './FormContext';
import { FormPages } from './FormPages';
import { type FormState, formOf } from './formState';
import { isComplete, visiblePages } from './pages';
import { SaveStatus } from './SaveStatus';
import { send } from './send';
import { hiddenBy } from './visibility';

interface Props {
  application: string;
  /** The pages of the form, without the nodes for the reviewers. */
  nodes: SchemaNode[];
  answers: SentAnswers;
  listed: Record<string, ChoiceOption[]>;
  fewOptions: number;
  maxRows: number;
}

/** The form of an application, a page at a time, whose answers are saved as they are given. */
export function ApplicationForm({ application, nodes, answers: sent, listed, fewOptions, maxRows }: Props) {
  const state = formOf(application, sent, send);
  const { answers, saving } = useSyncExternalStore(state.subscribe, state.current);
  const hidden = useMemo(() => hiddenBy(nodes, answers), [nodes, answers]);
  const pages = visiblePages(nodes, hidden);

  useEffect(() => {
    state.receive(sent);
    // The server showed the form to someone who can write to it, as once they are signed in again.
    state.reopen();
  }, [state, sent]);
  useSavedOnLeaving(state);

  const form: FormContextValue = {
    application,
    answers,
    hidden,
    refused: saving.refused,
    listed,
    fewOptions,
    maxRows,
    // Once the server takes no more answers, what is given would be lost.
    isReadOnly: saving.state === 'stopped',
    answer: (field, row, shown, options) => state.answer(field, row, shown, options),
    flush: () => state.flush(),
    addRow: (repetition) => state.addRow(repetition, crypto.randomUUID()),
    moveRow: (repetition, index, by) => state.moveRow(repetition, index, by),
    removeRow: (repetition, key) => state.removeRow(repetition, key),
  };

  return (
    <FormContext.Provider value={form}>
      <SaveStatus snapshot={saving} />
      <FormPages
        pages={pages}
        completed={pages.filter((page) => isComplete(page, answers, hidden)).map((page) => page.id)}
      >
        {(page) => <Nodes nodes={page.children} row={null} depth={0} />}
      </FormPages>
    </FormContext.Provider>
  );
}

/** The nodes that the answers don't hide, in the row they are in when they are repeated. */
function Nodes({ nodes, row, depth }: { nodes: SchemaNode[]; row: string | null; depth: number }) {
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
          <Heading node={node} depth={depth} />
          <Nodes nodes={node.children} row={row} depth={depth + 1} />
        </section>
      );
    case 'repetition':
      return <Repetition repetition={node} depth={depth} />;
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
      return <AnswerField field={node} row={row} />;
  }
}

function Heading({ node, depth }: { node: SchemaNode; depth: number }) {
  const Tag = depth === 0 ? 'h3' : 'h4';

  return (
    <header className="flex flex-col gap-1">
      <Tag className="font-medium text-fg">{node.label}</Tag>
      {node.description && <p className={`${muted} whitespace-pre-line`}>{node.description}</p>}
    </header>
  );
}

/** The rows of a repetition, each with the fields it repeats, which the applicant adds, moves and removes. */
function Repetition({ repetition, depth }: { repetition: SchemaNode; depth: number }) {
  const { t } = useLingui();
  const { answers, refused, isReadOnly, maxRows, addRow, moveRow, removeRow } = useForm();
  const rows = answers.rows[repetition.id] ?? [];
  const refusal = refused[repetition.id];
  const count = rows.length;
  const id = useId();

  return (
    <section className="flex flex-col gap-4">
      <Heading node={repetition} depth={depth} />
      {rows.map((row, index) => {
        const number = index + 1;
        const heading = `${id}-${row.key}`;

        return (
          <div
            key={row.key}
            role="group"
            aria-labelledby={heading}
            className="flex flex-col gap-6 rounded-control border border-line p-4"
          >
            <div className="flex items-center justify-between gap-2">
              <span id={heading} className="text-sm font-medium text-fg-muted">
                <Trans comment="Heading of one of the entries of a repeated group of fields, such as one child of a list of children">
                  Entry {number} of {count}
                </Trans>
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
                    onPress={() => removeRow(repetition, row.key)}
                  >
                    <Trash2 aria-hidden className="size-4" />
                  </IconButton>
                </div>
              )}
            </div>
            <Nodes nodes={repetition.children} row={row.key} depth={depth + 1} />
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
      {!isReadOnly && (
        <div className="flex flex-wrap items-center gap-3">
          <Button variant="secondary" isDisabled={count >= maxRows} onPress={() => addRow(repetition)}>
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
    </section>
  );
}

/**
 * Sends what is still being typed when the page is left, warns before a tab is closed on answers that aren't saved,
 * and sends again at once what didn't go through when the connection is back. What is on its way when the user goes
 * to another page of the app is still saved: the form outlives its page.
 */
function useSavedOnLeaving(state: FormState) {
  useEffect(() => {
    const warn = (event: BeforeUnloadEvent) => {
      state.flush();
      if (state.hasPending()) event.preventDefault();
    };
    const hide = () => {
      if (document.visibilityState === 'hidden') state.flush();
    };
    const resume = () => state.resume();
    const stopListening = router.on('before', () => state.flush());

    window.addEventListener('beforeunload', warn);
    document.addEventListener('visibilitychange', hide);
    window.addEventListener('online', resume);

    return () => {
      window.removeEventListener('beforeunload', warn);
      document.removeEventListener('visibilitychange', hide);
      window.removeEventListener('online', resume);
      stopListening();
    };
  }, [state]);
}
