import { Trans } from '@lingui/react/macro';
import { Check, CloudOff, LoaderCircle, TriangleAlert } from 'lucide-react';

import type { Snapshot } from './autosave';

/**
 * Whether the answers are saved, which the user is told without being interrupted. Only what keeps them from being
 * saved is announced: the answers are saved after each pause in typing, and that would be told over and over.
 */
export function SaveStatus({
  snapshot: { state, stopped },
  hasRefused,
}: {
  snapshot: Snapshot;
  /** Whether the form shows something that the server refused to save. */
  hasRefused: boolean;
}) {
  return (
    <div className="flex flex-col items-end self-end text-sm text-fg-muted">
      {state === 'saved' && !hasRefused && (
        <p className="flex items-center gap-2">
          <Check aria-hidden className="size-4" />
          <Trans comment="Above an application's form, once every answer given so far is saved">
            All answers saved
          </Trans>
        </p>
      )}
      {state === 'saving' && (
        <p className="flex items-center gap-2">
          <LoaderCircle aria-hidden className="size-4 animate-spin" />
          <Trans comment="Above an application's form, while the answers just given are sent">Saving…</Trans>
        </p>
      )}
      {/* Kept in the page while there is nothing to say, so that what comes in it is announced. */}
      <p role="status" className="flex items-center gap-2">
        {/* It stays while the others are saved, or it would be announced again after each. */}
        {hasRefused && (state === 'saved' || state === 'saving') && (
          <span className="flex items-center gap-2 text-error">
            <TriangleAlert aria-hidden className="size-4 shrink-0" />
            <Trans comment="Above an application's form, when the server refused some of the answers, which their fields tell">
              Some of your answers couldn't be saved.
            </Trans>
          </span>
        )}
        {state === 'retrying' && (
          <>
            <CloudOff aria-hidden className="size-4" />
            <Trans comment="Above an application's form, when the answers couldn't be sent, as when the connection is lost">
              Not saved yet. Trying again…
            </Trans>
          </>
        )}
        {state === 'paused' && (
          <span className="flex items-center gap-2 text-error">
            <TriangleAlert aria-hidden className="size-4 shrink-0" />
            <Trans comment="Above an application's form, when the user's session ended before their latest answers were sent">
              Your session has ended. Sign in again and come back to this form to save your latest answers.
            </Trans>
          </span>
        )}
        {state === 'stopped' && (
          <span className="flex items-center gap-2 text-error">
            <TriangleAlert aria-hidden className="size-4 shrink-0" />
            <span>
              <Trans comment="Above an application's form, when the server no longer takes its answers; followed by why">
                Your latest answers couldn't be saved.
              </Trans>{' '}
              {stopped}
            </span>
          </span>
        )}
      </p>
    </div>
  );
}
