import { Trans, useLingui } from '@lingui/react/macro';
import { History } from 'lucide-react';

import { useAnswer } from '../../useAnswer';
import { Button } from '../Button';
import { Dialog } from '../Dialog';
import { IconButton } from '../IconButton';
import type { SchemaNode } from '../schema/types';
import { muted } from '../styles';
import type { Shown } from './answers';
import { DoneBy } from './ApplicationHistory';
import { Written } from './CorrectionNotes';
import { writtenAnswer } from './summary';

/** An answer a field had at some point, as the form showed it then. */
interface Version {
  id: string;
  /** What it was sent with. Null when nobody answered: what was sent filled the field in, or hid it. */
  kind: 'draft' | 'owner_correction' | 'reviewer_correction' | 'review' | null;
  /** The email address of who wrote it. The applicant isn't told which reviewer did. */
  user?: string;
  at: string;
  /** Null when the field was cleared. */
  answer: Shown | null;
  /** What a number was counted in. */
  unit: SchemaNode['unit'];
  /** What filled the field in with it: the option picked of a choice, given by its label, or the start link. */
  filled_from?: { by: 'option'; choice: string | null } | { by: 'query' };
}

interface Props {
  /** The label of the field. */
  label: string;
  /** Where the server tells the versions of its answer. */
  url: string;
}

/** The button next to an answer that was changed, which opens the list of those the field had. */
export function AnswerVersions({ label, url }: Props) {
  const { t } = useLingui();
  const title = t({
    comment: 'Title of the list of the answers a field of an application had, and name of the button that opens it',
    message: `History of “${label}”`,
  });

  return (
    <Dialog
      trigger={
        <IconButton
          label={title}
          tooltip={t({
            comment: 'Tooltip of the button next to an answer that was changed, which lists the earlier ones',
            message: 'History of this answer',
          })}
        >
          <History aria-hidden className="size-4" />
        </IconButton>
      }
      title={title}
    >
      {(close) => (
        <>
          <Versions url={url} />
          <Button variant="secondary" className="self-end" onPress={close}>
            {t({ comment: 'Button that closes a dialog there is only something to read in', message: 'Close' })}
          </Button>
        </>
      )}
    </Dialog>
  );
}

function Versions({ url }: { url: string }) {
  const { i18n } = useLingui();
  const { answer, hasFailed } = useAnswer<{ versions: Version[] }>(url);

  if (answer) {
    return (
      <ol className="flex flex-col gap-4 text-sm">
        {answer.data.versions.map((version) => (
          <li key={version.id} className="flex flex-col gap-1 border-l-2 border-line pl-3">
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-medium">
                <VersionName {...version} />
              </span>
              <DoneBy {...version} />
            </div>
            <Written>{writtenAnswer(i18n, version, version.answer)}</Written>
            {version.filled_from && (
              <span className={muted}>
                <Source {...version.filled_from} />
              </span>
            )}
          </li>
        ))}
      </ol>
    );
  }

  return hasFailed ? (
    <p role="alert" className="text-sm text-error">
      <Trans comment="In place of the earlier answers of a field when they couldn't be fetched, as when the connection is lost">
        The history couldn't be loaded. Check your connection, then open it again.
      </Trans>
    </p>
  ) : (
    <p role="status" className={muted}>
      <Trans comment="In place of the earlier answers of a field while they are fetched">Loading the history…</Trans>
    </p>
  );
}

function Source(source: NonNullable<Version['filled_from']>) {
  if (source.by === 'query') {
    return (
      <Trans comment="In the history of an answer: the link the application was started from gave it">
        Filled in from the start link
      </Trans>
    );
  }

  const { choice } = source;

  return choice === null ? (
    <Trans comment="In the history of an answer: the option picked in another field, which is gone since, gave it">
      Filled in from another answer
    </Trans>
  ) : (
    <Trans comment="In the history of an answer: the option picked in the field called {choice} gave it">
      Filled in from “{choice}”
    </Trans>
  );
}

function VersionName({ kind, filled_from }: Pick<Version, 'kind' | 'filled_from'>) {
  switch (kind) {
    case 'draft':
      return (
        <Trans comment="In the history of an answer: it is the one the application was submitted with">
          Submitted answer
        </Trans>
      );
    case 'owner_correction':
      return <Trans comment="In the history of an answer: one of the applicants corrected it">Corrected</Trans>;
    case 'reviewer_correction':
      return (
        <Trans comment="In the history of an answer: a reviewer corrected what the applicant answered">
          Corrected by a reviewer
        </Trans>
      );
    case 'review':
      return (
        <Trans comment="In the history of an answer to a field that only the reviewers see: one of them gave it">
          Answered by a reviewer
        </Trans>
      );
    case null:
      return filled_from ? (
        <Trans comment="In the history of an answer to a field that only the reviewers see: what the applicant answered elsewhere filled it in">
          Filled in automatically
        </Trans>
      ) : (
        <Trans comment="In the history of an answer to a field that only the reviewers see: it was cleared as another answer hid the field">
          Cleared automatically
        </Trans>
      );
  }
}
