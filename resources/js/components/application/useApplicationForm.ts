import { router, usePage } from '@inertiajs/react';
import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';

import type { SharedProps } from '../../types';
import type { ChoiceOption, SchemaNode } from '../schema/types';
import { fieldOfKey, type SentAnswers } from './answers';
import { changesOf, conflictsShown, pagesInConflict, type SentCorrection } from './changes';
import type { FormContextValue } from './FormContext';
import { FormState, formOf } from './formState';
import { shownNumbers } from './numbers';
import { latestNow, refusalsByKey, refusedIn, unmetIn, visiblePages } from './pages';
import { send } from './send';
import { useReloadedOnReturn } from './useReloadedOnReturn';
import { hiddenBy, placed, withReadOnly } from './visibility';

export interface FormOptions {
  /** The address the answers are saved under. */
  path: string;
  /** The pages of the form, with the nodes for the reviewers only when it is one of them who answers those. */
  nodes: SchemaNode[];
  answers: SentAnswers;
  listed: Record<string, ChoiceOption[]>;
  fewOptions: number;
  maxRows: number;
  /** What is changed of an application that is submitted: a correction, or a review. */
  correction?: SentCorrection;
  /** Whom the fields that are answered are for. */
  audience?: SchemaNode['audience'];
}

/** The answers of a form as they are given and saved, with what its fields and what sends it go by. */
export function useApplicationForm({
  path,
  nodes,
  answers: sent,
  listed,
  fewOptions,
  maxRows,
  correction: sentCorrection,
  audience = 'everyone',
}: FormOptions) {
  const {
    url,
    props: { auth, errors },
  } = usePage<SharedProps>();
  // The server that renders the page serves everyone, and is no tab to keep a form in.
  const state = import.meta.env.SSR
    ? new FormState(path, sent, send, sentCorrection)
    : formOf(auth.user?.id ?? null, path, sent, send, sentCorrection);
  const view = useSyncExternalStore(state.subscribe, state.current, state.current);
  const { answers: kept, saving } = view;
  // A reviewer who answers the fields for them only changes nothing of the others.
  const answers = useMemo(() => (audience === 'everyone' ? withReadOnly(nodes, kept) : kept), [nodes, kept, audience]);
  const hidden = useMemo(() => hiddenBy(nodes, answers), [nodes, answers]);
  const numbers = useMemo(() => shownNumbers(nodes, answers, hidden), [nodes, answers, hidden]);
  const correction = useMemo(
    () => view.correction && { ...view.correction, conflicts: conflictsShown(view.correction.conflicts, hidden) },
    [view.correction, hidden],
  );
  const main = correction?.main;
  const hiddenInMain = useMemo(() => (main ? hiddenBy(nodes, main) : new Set<string>()), [nodes, main]);
  const changes = useMemo(
    () => (main ? changesOf(nodes, main, answers, hiddenInMain, hidden) : []),
    [nodes, main, answers, hiddenInMain, hidden],
  );
  const pages = visiblePages(nodes, hidden);
  const now = latestNow();
  // The page that tells what was refused comes with the answers that were.
  const invalid = refusalsByKey(errors, unmetIn(pages, answers, hidden, now, audience), answers.values, sent.values);
  // Why it did, by field.
  const reasons = Object.fromEntries(Object.entries(invalid).map(([key, error]) => [fieldOfKey(key), error]));
  const [isSubmitting, setIsSubmitting] = useState(false);
  // The step the form is shown at, while it is.
  const step = useRef<string | null>(null);

  useEffect(() => {
    step.current = url;

    return () => {
      step.current = null;
    };
  }, [url]);

  useEffect(() => {
    const isReceived = state.receive(sent, sentCorrection);
    // The server showed the form to someone who can write to it, as once they are signed in again.
    state.reopen();
    if (isReceived) return;

    // What the server showed came ahead of the answers on their way to it: it is asked again once it has them.
    let isLeft = false;
    state.flush();
    void state.settled().then((settled) => {
      // One that is out of date is loaded again anyway.
      if (!isLeft && settled.state === 'saved' && !settled.isOutdated) router.reload();
    });

    return () => {
      isLeft = true;
    };
  }, [state, sent, sentCorrection]);
  useFlushedOnLeaving(state);

  useReloadedOnReturn(path, saving.state === 'paused');

  // What became of the form is told by the page loaded again, as once it was submitted or changed meanwhile.
  useEffect(() => {
    if (saving.isOutdated) router.reload();
  }, [saving.isOutdated]);

  /** Sends the form to the address once its answers are all saved. One it shows that the server refused, or that can't be sent, keeps it. */
  async function submitTo(action: string) {
    setIsSubmitting(true);
    state.flush();
    const [from, edits] = [step.current, state.edited()];
    const wasOutdated = state.current().saving.isOutdated;
    const settled = await state.settled();
    const { answers } = state.current();

    // What would be sent isn't the form that is shown.
    if (settled.isOutdated) {
      setIsSubmitting(false);
      // It is loaded again as soon as it is out of date, unless that failed.
      if (wasOutdated) router.reload();
      return;
    }

    // That can take as long as the connection is lost: whoever left the step or went on answering no longer submits.
    // What a choice that was on its way filled in is no answer of theirs.
    const isGivenUp = step.current !== from || state.edited() !== edits;
    const hidden = hiddenBy(nodes, withReadOnly(nodes, answers));
    const kept = refusedIn(visiblePages(nodes, hidden), answers, hidden, settled.refused, audience);

    if (isGivenUp || settled.state !== 'saved' || kept.length > 0) {
      setIsSubmitting(false);
      return;
    }

    router.post(action, {}, { onFinish: () => setIsSubmitting(false) });
  }

  const form: FormContextValue = {
    path,
    audience,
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
    correction,
    hiddenInMain,
    revertAnswer: (field, row) => state.revertAnswer(field, row),
    revertRow: (repetition, row) => state.revertRow(repetition, row),
    restoreDeletedRow: (conflict) => state.restoreDeletedRow(conflict),
    placeRow: (repetition, row, position) => state.placeRow(repetition, row, position),
  };

  return {
    form,
    saving,
    pages,
    // What couldn't be saved of what the form shows, which keeps it from being sent.
    refused: refusedIn(pages, answers, hidden, saving.refused, audience),
    now,
    changes,
    inConflict: pagesInConflict(pages, correction?.conflicts ?? []),
    errors,
    reasons,
    /** Whether the server refused the submission for a field of the page, whose answer is still the one it refused. */
    isRefused: (page: SchemaNode) => placed([page]).some(({ node }) => node.id in reasons),
    submitTo,
    isSubmitting,
  };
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
