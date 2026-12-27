import { useEffect, useState } from 'react';

/** How long the user has to stop typing for before the server is asked. */
const pause = 300;

export interface Answer<T> {
  url: string;
  data: T;
}

interface Asked<T> {
  /** The last answer. It may still be the one to an earlier URL while the answer to this one is on its way. */
  answer: Answer<T> | undefined;
  /** Whether the question was refused or never reached the server: no answer to it is on its way. */
  hasFailed: boolean;
}

interface Question {
  answer: Promise<unknown>;
  /** How many wait for the answer: the last to give up on it takes the question back. */
  waiting: number;
  controller: AbortController;
}

/** The questions on their way, by their URL. All that ask the same, as the entries of a repetition do, ask it once. */
const questions = new Map<string, Question>();

export function ask(url: string): { answer: Promise<unknown>; giveUp: () => void } {
  const question = questions.get(url) ?? send(url);
  question.waiting += 1;

  return {
    answer: question.answer,
    giveUp: () => {
      question.waiting -= 1;
      if (question.waiting > 0) return;

      question.controller.abort();
      if (questions.get(url) === question) questions.delete(url);
    },
  };
}

function send(url: string): Question {
  const controller = new AbortController();
  const answer = fetch(url, { signal: controller.signal, headers: { Accept: 'application/json' } })
    .then((response) => {
      if (!response.ok) throw new Error(`Answered with ${response.status}.`);

      return response.json() as Promise<unknown>;
    })
    .finally(() => {
      if (questions.get(url) === question) questions.delete(url);
    });
  const question: Question = { answer, waiting: 0, controller };
  questions.set(url, question);

  return question;
}

/** What the server answers to a question asked with a URL, once the user has stopped typing. */
export function useAnswer<T>(url: string | null): Asked<T> {
  const [answer, setAnswer] = useState<Answer<T>>();
  const [failed, setFailed] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const hasFailed = url !== null && failed === url;

  useEffect(() => {
    if (url === null) return;

    let isLeft = false;
    let giveUp = () => {};
    const timer = setTimeout(async () => {
      const question = ask(url);
      giveUp = question.giveUp;

      try {
        const data = (await question.answer) as T;
        // A question that was given up gave way to another, which has its own answer.
        if (isLeft) return;

        setAnswer({ url, data });
        setFailed(null);
      } catch {
        if (!isLeft) setFailed(url);
      }
    }, pause);

    return () => {
      isLeft = true;
      clearTimeout(timer);
      giveUp();
    };
  }, [url, attempt]);

  // A question that failed is asked again once the connection is back, or the user is.
  useEffect(() => {
    if (!hasFailed) return;

    const askAgain = () => {
      if (document.visibilityState === 'visible') setAttempt((attempt) => attempt + 1);
    };
    window.addEventListener('online', askAgain);
    document.addEventListener('visibilitychange', askAgain);

    return () => {
      window.removeEventListener('online', askAgain);
      document.removeEventListener('visibilitychange', askAgain);
    };
  }, [hasFailed]);

  return { answer, hasFailed };
}
