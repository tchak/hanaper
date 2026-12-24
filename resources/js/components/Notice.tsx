import { usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

/** What the server flashes (src/http/notice.rs), in the language of the page. */
export interface Flashed {
  message: string;
  /** Whether it tells of something that wasn't done. */
  is_refusal: boolean;
}

/** How long, in milliseconds, the region of a new page is left empty: long enough for a browser to tell of it. */
const DELAY = 100;

/**
 * The confirmation of what the previous request did, if it left one. Screen readers only announce what changes in a
 * region they know of, and each page comes with a new one: it is there first, and says it a moment later.
 */
export function Notice() {
  const notice = usePage().flash.notice as Flashed | undefined;
  const [isReady, setReady] = useState(false);

  useEffect(() => {
    const timer = setTimeout(() => setReady(true), DELAY);

    return () => clearTimeout(timer);
  }, []);

  return (
    <div role="status">
      {isReady && notice && (
        <p
          className={`rounded-box border px-4 py-3 text-sm ${
            notice.is_refusal
              ? 'border-warning-line bg-warning-soft text-warning-soft-fg'
              : 'border-success-line bg-success-soft text-success-soft-fg'
          }`}
        >
          {notice.message}
        </p>
      )}
    </div>
  );
}
