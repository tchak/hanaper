import { router, usePage } from '@inertiajs/react';
import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';

import type { SharedProps } from '../../types';
import type { ChoiceOption, SchemaNode } from '../schema/types';
import { answerKey, type SentAnswers } from './answers';
import { changesOf, pagesInConflict, type SentCorrection } from './changes';
import type { FormContextValue } from './FormContext';
import { FormState, formOf } from './formState';
import { shownNumbers } from './numbers';
import { latestNow, refusalsByKey, refusedIn, type Unmet, unmetIn, visiblePages } from './pages';
import { isShown, send } from './send';
import { hiddenBy } from './visibility';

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
  const { answers, saving, correction } = useSyncExternalStore(state.subscribe, state.current, state.current);
  const hidden = useMemo(() => hiddenBy(nodes, answers), [nodes, answers]);
  const numbers = useMemo(() => shownNumbers(nodes, answers, hidden), [nodes, answers, hidden]);
  const main = correction?.main;
  const hiddenInMain = useMemo(() => (main ? hiddenBy(nodes, main) : new Set<string>()), [nodes, main]);
  const changes = useMemo(() => (main ? changesOf(nodes, main, answers) : []), [nodes, main, answers]);
  const pages = visiblePages(nodes, hidden);
  const now = latestNow();
  const invalid = refusalsByKey(errors, unmetIn(pages, answers, hidden, now, audience));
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

  useResumedOnReturn(path, saving.state === 'paused');

  // What became of the form is told by the page loaded again, as once it was submitted or changed meanwhile.
  useEffect(() => {
    if (saving.isOutdated) router.reload();
  }, [saving.isOutdated]);

  /** Sends the form to the address once its answers are all saved. One it shows that the server refused, or that can't be sent, keeps it. */
  async function submitTo(action: string) {
    setIsSubmitting(true);
    state.flush();
    const [from, submitted] = [step.current, state.current().answers];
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
    const isGivenUp = step.current !== from || answers !== submitted;
    const hidden = hiddenBy(nodes, answers);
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
    isInvalid: ({ field, row }: Unmet) => answerKey(field, row) in invalid,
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

/**
 * Loads the page again when the user comes back to it after they signed in elsewhere, as in another tab: what waited
 * since their session ended is then sent, once the page says who is signed in. The form stays as it is for as long as
 * nobody who can see it is.
 */
function useResumedOnReturn(path: string, isPaused: boolean) {
  useEffect(() => {
    if (!isPaused) return;

    let isLeft = false;
    let isAsking = false;
    const comeBack = async () => {
      // Coming back to a tab may tell of both.
      if (isAsking || document.visibilityState === 'hidden') return;

      isAsking = true;
      const isSignedIn = await isShown(path);
      isAsking = false;
      if (isSignedIn && !isLeft) router.reload();
    };

    window.addEventListener('focus', comeBack);
    document.addEventListener('visibilitychange', comeBack);

    return () => {
      isLeft = true;
      window.removeEventListener('focus', comeBack);
      document.removeEventListener('visibilitychange', comeBack);
    };
  }, [path, isPaused]);
}
