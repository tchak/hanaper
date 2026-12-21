import { usePage } from '@inertiajs/react';
import { Plural, Trans, useLingui } from '@lingui/react/macro';
import { useCallback, useRef } from 'react';

import { Button } from '../Button';
import { ConfirmDialog } from '../ConfirmDialog';
import { Form } from '../Form';
import { Link } from '../Link';
import type { ChoiceOption, SchemaNode } from '../schema/types';
import { muted } from '../styles';
import type { SentAnswers } from './answers';
import { FillableSummary } from './AnswerSummary';
import type { SentCorrection } from './changes';
import { RowConflicts } from './CorrectionNotes';
import { FormContext } from './FormContext';
import { FormNodes } from './FormNodes';
import { pageIn, unmetIn, urlOf } from './pages';
import { SaveStatus } from './SaveStatus';
import { useApplicationForm } from './useApplicationForm';
import { placed } from './visibility';

/** What a reviewer has open of the fields for the reviewers only, as the server sends it. */
export interface SentAssessment extends SentCorrection {
  /** The answers of the application, with those they changed. */
  answers: SentAnswers;
  listed: Record<string, ChoiceOption[]>;
  few_options: number;
  max_rows: number;
}

interface Props {
  /** The address of the assessment. */
  path: string;
  /** The pages of the form, with the nodes for the reviewers only. */
  nodes: SchemaNode[];
  assessment: SentAssessment;
}

/**
 * The answers of an application as its reviewers read them, with the fields for them only to fill in. What they answer
 * is saved as they go, and put on the application once they submit it, whatever page of the form it is on.
 */
export function AssessmentForm({ path, nodes, assessment }: Props) {
  const { t } = useLingui();
  const { url } = usePage();
  const { form, saving, pages, now, changes, inConflict, errors, isInvalid, submitTo, isSubmitting } =
    useApplicationForm({
      path,
      nodes,
      answers: assessment.answers,
      listed: assessment.listed,
      fewOptions: assessment.few_options,
      maxRows: assessment.max_rows,
      correction: assessment,
      audience: 'reviewers',
    });
  const { answers, hidden } = form;
  const withErrors = pages.filter(
    (page) =>
      inConflict.includes(page) ||
      placed([page]).some(({ node }) => Object.keys(saving.refused).some((key) => key.split(':')[0] === node.id)) ||
      unmetIn([page], answers, hidden, now, 'reviewers').some(isInvalid),
  );
  const refusedRows = placed(pages).filter(({ node }) => node.type === 'repetition' && node.id in errors);
  // Where the reviewer is, for the application to be shown there once they are done.
  const page = pageIn(url, pages);
  const place = page ? `?${new URLSearchParams({ page: page.id })}` : '';
  const conflicts = form.correction?.conflicts.length ?? 0;
  const count = changes.length;
  const land = useLanding(url);

  return (
    <FormContext.Provider value={form}>
      <FillableSummary
        nodes={nodes}
        answers={answers}
        invalid={withErrors.map(({ id }) => id)}
        fillable={{
          card: (nodes, row, depth) => (
            <div className="flex flex-col gap-6">
              <FormNodes nodes={nodes} row={row} depth={depth} />
            </div>
          ),
          rows: (repetition) => <RowConflicts repetition={repetition} />,
          onCardShown: land,
        }}
      />

      <section
        aria-label={t({
          comment: 'Accessible name of the bar from which a reviewer submits what they answered for the reviewers only',
          message: 'Your answers',
        })}
        className="sticky bottom-0 z-1 flex flex-wrap items-center justify-between gap-x-6 gap-y-3 rounded-box border border-line bg-surface px-6 py-4 shadow-xl"
      >
        <div className="flex flex-col gap-1 text-sm">
          <p className="font-medium text-fg">
            {count === 0 ? (
              <Trans>You haven't changed anything yet.</Trans>
            ) : (
              <Plural
                comment="In the bar from which a reviewer submits what they answered in the fields for the reviewers only"
                value={count}
                one="# change to submit"
                other="# changes to submit"
              />
            )}
          </p>
          {withErrors.length > 0 ? (
            <p role="alert" className="flex flex-wrap gap-x-2 text-error">
              {conflicts > 0 ? (
                <Trans comment="Followed by links to the pages of the form where the reviewer has to choose between their answers and somebody else's">
                  Some of what you changed was changed meanwhile. Choose what to keep on:
                </Trans>
              ) : (
                <Trans comment="Followed by links to the pages of the form that hold answers the server refused">
                  Some of your answers have to be corrected on:
                </Trans>
              )}
              {withErrors.map(({ id, label }) => (
                <Link key={id} href={urlOf(url, id)}>
                  {label}
                </Link>
              ))}
            </p>
          ) : (
            <p className={muted}>
              <Trans>Only you see your changes until you submit them.</Trans>
            </p>
          )}
          {refusedRows.map(({ node: { id, label } }) => (
            <p key={id} role="alert" className="text-error">
              <Trans comment="Why a repeated group of fields was refused, as in: Children: A repetition holds 100 rows at most.">
                {label}: {errors[id]}
              </Trans>
            </p>
          ))}
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <SaveStatus snapshot={saving} />
          <ConfirmDialog
            trigger={
              <Button variant="secondary">
                <Trans comment="Button that gives up what a reviewer answered in the fields for the reviewers only, and didn't submit">
                  Discard
                </Trans>
              </Button>
            }
            title={t`Discard your changes?`}
            confirmLabel={t({
              comment: 'Button that confirms what a reviewer answered in the fields for the reviewers only is given up',
              message: 'Discard',
            })}
            action={`${path}${place}`}
            method="delete"
          >
            <Trans>
              What you changed in the fields for reviewers only will be lost, on every page. The application will stay
              as it is.
            </Trans>
          </ConfirmDialog>
          <Button
            onPress={() => void submitTo(`${path}/merge${place}`)}
            isDisabled={count === 0 || conflicts > 0 || Object.keys(saving.refused).length > 0}
            isPending={isSubmitting}
          >
            <Trans comment="Button that puts on the application what a reviewer answered in the fields for the reviewers only, which the other reviewers then see">
              Submit
            </Trans>
          </Button>
        </div>
      </section>
    </FormContext.Provider>
  );
}

/**
 * Goes to the card the reviewer came to answer from, which the URL names, once it is on the page: the steps of the form
 * only show it after they are rendered. It is gone to once, as the URL keeps it from a page of the form to the next.
 */
function useLanding(url: string) {
  const awaited = useRef(new URLSearchParams(url.split('?')[1]).get('card'));

  return useCallback((card: string, element: HTMLElement) => {
    if (card !== awaited.current) return;

    awaited.current = null;
    element.focus({ preventScroll: true });
    element.scrollIntoView({ block: 'start' });
  }, []);
}

interface ButtonProps {
  path: string;
  /** The page of the form the card is on. */
  page: string | undefined;
  card: string;
  hasAssessment: boolean;
}

/** Leads from a card of what is for the reviewers only to answering it, and the others with it. */
export function AssessmentButton({ path, page, card, hasAssessment }: ButtonProps) {
  const place = new URLSearchParams({ ...(page && { page }), card });

  return (
    <Form action={`${path}?${place}`} method="post" options={{ preserveScroll: true }}>
      {({ processing }) => (
        <Button type="submit" variant="secondary" isPending={processing}>
          {hasAssessment ? (
            <Trans comment="Button on a card of fields for the reviewers only, which goes on with the answers the reviewer hasn't submitted">
              Continue answering
            </Trans>
          ) : (
            <Trans comment="Button on a card of fields for the reviewers only, which lets the reviewer fill them in">
              Answer
            </Trans>
          )}
        </Button>
      )}
    </Form>
  );
}
