import { useEffect, useState } from 'react';

/** How long the user has to stop typing for before the server is asked. */
const pause = 300;

export interface Answer<T> {
  url: string;
  data: T;
}

/**
 * The server's last answer to a question asked with a URL, once the user has stopped typing.
 * It may still be the answer to an earlier URL while the answer to this one is on its way.
 */
export function useAnswer<T>(url: string | null): Answer<T> | undefined {
  const [answer, setAnswer] = useState<Answer<T>>();

  useEffect(() => {
    if (url === null) return;

    const controller = new AbortController();
    const timer = setTimeout(async () => {
      try {
        const response = await fetch(url, { signal: controller.signal, headers: { Accept: 'application/json' } });

        if (response.ok) setAnswer({ url, data: (await response.json()) as T });
      } catch {
        // Left unanswered, as when the request is aborted: what asked goes on with what it has.
      }
    }, pause);

    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [url]);

  return answer;
}
