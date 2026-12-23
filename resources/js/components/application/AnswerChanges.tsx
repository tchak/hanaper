import { Trans, useLingui } from '@lingui/react/macro';

import { NodeBadges } from '../schema/NodeBadges';
import type { SchemaNode } from '../schema/types';
import { muted } from '../styles';
import type { Change } from './changes';
import { RowSummary, Written } from './CorrectionNotes';
import { writtenAnswer } from './summary';

interface Props {
  changes: Change[];
  /** Whether they were made some time ago: what they left may have been changed again since. */
  isPast?: boolean;
}

/** What was changed of the answers of an application, or is about to be: each answer before and after, and the entries. */
export function AnswerChanges({ changes, isPast = false }: Props) {
  return (
    <ul className="flex flex-col gap-4 text-sm">
      {changes.map((change) => (
        <li
          key={`${change.type} ${change.type === 'answer' ? change.field.id : change.repetition.id} ${change.row}`}
          className="flex flex-col gap-1 border-l-2 border-line pl-3"
        >
          <ChangeItem change={change} isPast={isPast} />
        </li>
      ))}
    </ul>
  );
}

function ChangeItem({ change, isPast }: { change: Change; isPast: boolean }) {
  const { t, i18n } = useLingui();

  if (change.type === 'answer') {
    const { field, entry, before, after } = change;

    return (
      <>
        {entry && <EntryName {...entry} />}
        <span className="flex flex-wrap items-center gap-2 font-medium text-fg">
          {field.label}
          <NodeBadges node={{ audience: field.audience }} />
        </span>
        <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1">
          <dt className={muted}>
            {t({ comment: 'Label next to the answer a field had before it was corrected', message: 'Before' })}
          </dt>
          <dd>
            <Written>{writtenAnswer(i18n, field, before)}</Written>
          </dd>
          <dt className={muted}>
            {isPast
              ? t({ comment: 'Label next to the answer a past correction gave to a field', message: 'After' })
              : t({ comment: 'Label next to the answer a field has once it is corrected', message: 'Now' })}
          </dt>
          <dd>
            <Written>{writtenAnswer(i18n, field, after)}</Written>
          </dd>
        </dl>
      </>
    );
  }

  const { label } = change.repetition;

  if (change.type === 'row_moved') {
    const { number } = change;

    return (
      <span className="font-medium text-fg">
        <Trans comment="A correction to a repeated group of fields, as in: Children: an entry moved, to be entry 2">
          {label}: an entry moved, to be entry {number}
        </Trans>
      </span>
    );
  }

  return (
    <>
      <span className="font-medium text-fg">
        {change.type === 'row_added' ? (
          <Trans comment="A correction to a repeated group of fields, as in: Children: an entry added">
            {label}: an entry added
          </Trans>
        ) : (
          <Trans comment="A correction to a repeated group of fields, as in: Children: an entry removed">
            {label}: an entry removed
          </Trans>
        )}
      </span>
      <RowSummary answers={change.answers} />
    </>
  );
}

function EntryName({ repetition: { label }, number }: { repetition: SchemaNode; number: number }) {
  return (
    <span className={muted}>
      <Trans comment="Above a field that was corrected, the entry of a repeated group of fields it is in, as in: Children, entry 2">
        {label}, entry {number}
      </Trans>
    </span>
  );
}
