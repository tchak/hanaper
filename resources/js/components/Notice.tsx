import { usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

/** What the server flashes (src/http/notice.rs), in the language of the page. */
export interface Flashed {
  message: string;
  /** Whether it tells of something that wasn't done. */
  is_refusal: boolean;
}

/** How long, in milliseconds, the region is left empty ahead of a notice: long enough for a browser to tell of it. */
const DELAY = 100;

/**
 * The confirmation of what the previous request did, if it left one. Screen readers only announce what changes in a
 * region they know of, and each page comes with a new one: it is there first, and says it a moment later. So it is
 * for each notice of a page that stays, as the same words twice would change nothing.
 */
export function Notice() {
  const notice = usePage().flash.notice as Flashed | undefined;
  // The notice that the region has been left empty for. Each answer of the server comes with its own.
  const [announced, setAnnounced] = useState<Flashed>();

  useEffect(() => {
    const timer = setTimeout(() => setAnnounced(notice), DELAY);

    return () => clearTimeout(timer);
  }, [notice]);

  return (
    <div role="status">
      {notice && notice === announced && (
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
