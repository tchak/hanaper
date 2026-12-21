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

/** What the server answers to a question asked with a URL, once the user has stopped typing. */
export function useAnswer<T>(url: string | null): Asked<T> {
  const [answer, setAnswer] = useState<Answer<T>>();
  const [failed, setFailed] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const hasFailed = url !== null && failed === url;

  useEffect(() => {
    if (url === null) return;

    const controller = new AbortController();
    const timer = setTimeout(async () => {
      try {
        const response = await fetch(url, { signal: controller.signal, headers: { Accept: 'application/json' } });

        if (!response.ok) throw new Error(`Answered with ${response.status}.`);

        setAnswer({ url, data: (await response.json()) as T });
        setFailed(null);
      } catch {
        // A question that is aborted gave way to another, which has its own answer.
        if (!controller.signal.aborted) setFailed(url);
      }
    }, pause);

    return () => {
      clearTimeout(timer);
      controller.abort();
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
