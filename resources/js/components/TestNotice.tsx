import { Trans } from '@lingui/react/macro';

/** Warns the owners and the reviewers of an application to a draft repository that it won't last. */
export function TestNotice() {
  return (
    <p className="rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg">
      <Trans comment="Banner on every page about the applications to a repository that is still a draft, for applicants and reviewers">
        This is only a test: this repository isn't published yet. Every application made to it until then will be
        deleted when it is published.
      </Trans>
    </p>
  );
}
