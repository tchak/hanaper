import { Trans } from '@lingui/react/macro';

/** In place of the options of a choice that are looked up, when the server didn't tell them. */
export function OptionsUnavailable() {
  return (
    <p role="alert" className="text-sm text-error">
      <Trans comment="Shown in place of the options of a choice field when they couldn't be fetched, as when the connection is lost">
        The options couldn't be loaded. Check your connection, then search again.
      </Trans>
    </p>
  );
}
