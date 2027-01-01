import { Trans } from '@lingui/react/macro';

/** What people name a repository or an application by, which a click selects whole. */
export function ShortId({ id }: { id: string }) {
  return (
    <span>
      <span className="sr-only">
        <Trans comment="Read out before the identifier of a repository or an application, which is shown on its own">
          ID
        </Trans>{' '}
      </span>
      <span className="font-mono text-sm text-fg-muted select-all">{id}</span>
    </span>
  );
}
