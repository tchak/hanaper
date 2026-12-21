import { router, usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { ArrowDown, ArrowUp, Trash2 } from 'lucide-react';
import { useEffect, useId, useMemo, useState, useSyncExternalStore } from 'react';

import { Button } from '../Button';
import { IconButton } from '../IconButton';
import { muted } from '../styles';
import type { SharedProps } from '../../types';
import { SectionNumber } from '../schema/SectionNumber';
import type { ChoiceOption, SchemaNode } from '../schema/types';
import { AnswerField } from './AnswerField';
import { answerKey, type Row, type SentAnswers } from './answers';
import { FormContext, type FormContextValue, useForm } from './FormContext';
import { FormPages } from './FormPages';
import { FormState, formOf } from './formState';
import { shownNumbers } from './numbers';
import { lacksOf, latestNow, REVIEW, refusalsByKey, unmetIn, visiblePages } from './pages';
import { isSubmittable, ReviewStep, type Submission } from './ReviewStep';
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
  submission: Submission;
}

/**
 * The form of an application, a page at a time, whose answers are saved as they are given, then a step to review it
 * and submit it from.
 */
export function ApplicationForm({ application, nodes, answers: sent, listed, fewOptions, maxRows, submission }: Props) {
  const { t } = useLingui();
  const { auth, errors } = usePage<SharedProps>().props;
  // The server that renders the page serves everyone, and is no tab to keep a form in.
  const state = import.meta.env.SSR
    ? new FormState(application, sent, send)
    : formOf(auth.user?.id ?? null, application, sent, send);
  const { answers, saving } = useSyncExternalStore(state.subscribe, state.current, state.current);
  const hidden = useMemo(() => hiddenBy(nodes, answers), [nodes, answers]);
  const numbers = useMemo(() => shownNumbers(nodes, answers, hidden), [nodes, answers, hidden]);
  const pages = visiblePages(nodes, hidden);
  const now = latestNow();
  const invalid = refusalsByKey(errors, unmetIn(pages, answers, hidden, now));
  const lacking = pages
    .map((page) => ({ page, lacks: lacksOf(page, answers, hidden, saving.refused, now) }))
    .filter(({ lacks }) => lacks.length > 0);

  useEffect(() => {
    state.receive(sent);
    // The server showed the form to someone who can write to it, as once they are signed in again.
    state.reopen();
  }, [state, sent]);
  useFlushedOnLeaving(state);
  const review = useId();
  const [isSubmitting, setIsSubmitting] = useState(false);

  // What became of the form is told by the page loaded again, as once it was submitted meanwhile.
  useEffect(() => {
    if (saving.isOutdated) router.reload();
  }, [saving.isOutdated]);

  /** Submits the draft once its answers are all saved. One the server refused, or that can't be sent, keeps it. */
  async function submit() {
    setIsSubmitting(true);
    state.flush();
    const settled = await state.settled();

    if (settled.state !== 'saved' || Object.keys(settled.refused).length > 0) {
      setIsSubmitting(false);
      return;
    }

    router.post(`/applications/${application}/submission`, {}, { onFinish: () => setIsSubmitting(false) });
  }

  const form: FormContextValue = {
    application,
    answers,
    hidden,
    numbers,
    refused: saving.refused,
    invalid,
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
    restoreRow: (repetition, row) => state.restoreRow(repetition, row),
  };

  return (
    <FormContext.Provider value={form}>
      <SaveStatus snapshot={saving} />
      <FormPages
        pages={pages}
        completed={pages.filter((page) => !lacking.some((lack) => lack.page === page)).map((page) => page.id)}
        invalid={pages
          .filter((page) =>
            unmetIn([page], answers, hidden, now).some(({ field, row }) => answerKey(field, row) in invalid),
          )
          .map((page) => page.id)}
        final={{
          id: REVIEW,
          label: t({
            comment: 'Title of the last step of an application form, after its pages, from which it is sent',
            message: 'Review and submit',
          }),
          content: (
            <ReviewStep
              form={review}
              nodes={pages}
              answers={answers}
              lacking={lacking}
              errors={errors}
              submission={submission}
              onSubmit={submit}
            />
          ),
          action: isSubmittable(submission) && (
            <Button type="submit" form={review} isDisabled={lacking.length > 0} isPending={isSubmitting}>
              <Trans comment="Button at the end of an application form that sends it, as for a job or a grant">
                Submit
              </Trans>
            </Button>
          ),
        }}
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
          <Heading node={node} row={row} depth={depth} />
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

/** The rows of a repetition, each with the fields it repeats, which the applicant adds, moves and removes. */
function Repetition({ repetition, depth }: { repetition: SchemaNode; depth: number }) {
  const { t } = useLingui();
  const { answers, refused, isReadOnly, maxRows, addRow, moveRow, removeRow, restoreRow } = useForm();
  const rows = answers.rows[repetition.id] ?? [];
  const refusal = refused[repetition.id];
  const count = rows.length;
  const id = useId();
  // The row last removed, which can be put back until another is added or removed.
  const [removed, setRemoved] = useState<{ row: Row; number: number } | null>(null);

  return (
    <section className="flex flex-col gap-4">
      <Heading node={repetition} row={null} depth={depth} />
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
                    onPress={() => {
                      removeRow(repetition, row.key);
                      setRemoved({ row, number });
                    }}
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
      {removed && !isReadOnly && (
        <div className="flex flex-wrap items-center gap-3">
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
            onPress={() => {
              restoreRow(repetition, removed.row);
              setRemoved(null);
            }}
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
    </section>
  );
}

/**
 * Sends what is still being typed when the page is left, or the tab hidden. What is on its way when the user goes to
 * another page of the app is still saved, and the tab still warns before it is closed on it: the form outlives its
 * page.
 */
function useFlushedOnLeaving(state: FormState) {
  useEffect(() => {
    const hide = () => {
      if (document.visibilityState === 'hidden') state.flush();
    };
    const stopListening = router.on('before', () => state.flush());

    document.addEventListener('visibilitychange', hide);

    return () => {
      document.removeEventListener('visibilitychange', hide);
      stopListening();
    };
  }, [state]);
}
