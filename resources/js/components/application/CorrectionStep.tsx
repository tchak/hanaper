import { usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';
import type { FormEvent } from 'react';
import { Form } from 'react-aria-components';

import { Link } from '../Link';
import { muted } from '../styles';
import type { SchemaNode } from '../schema/types';
import type { Change } from './changes';
import { RowSummary, Written } from './CorrectionNotes';
import { type Lack, urlOf } from './pages';
import { LackingPages } from './ReviewStep';
import { writtenAnswer } from './summary';

interface Props {
  /** The id of its form, which the button that sends the correction, under the step, names. */
  form: string;
  changes: Change[];
  /** The pages where something has to be settled before the correction is sent. */
  inConflict: SchemaNode[];
  lacking: { page: SchemaNode; lacks: Lack[] }[];
  /** Why the server refused the correction, by field. */
  errors: Record<string, string>;
  /** What the server refused of whole repetitions, which no field tells. */
  refused: { repetition: SchemaNode; error: string }[];
  onSubmit: () => void;
}

/** The step after the pages of a correction, from which it is sent: what it changes, and what keeps it from being sent. */
export function CorrectionStep({ form, changes, inConflict, lacking, errors, refused, onSubmit }: Props) {
  const { url } = usePage();

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    onSubmit();
  }

  return (
    <div className="flex flex-col gap-8">
      {inConflict.length > 0 && (
        <section className="flex flex-col gap-3 rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg">
          <h3 className="font-medium">
            <Trans>Some of what you changed was changed meanwhile</Trans>
          </h3>
          <p>
            <Trans>Choose what to keep on these pages before you send your corrections:</Trans>
          </p>
          <ul className="flex flex-col gap-1">
            {inConflict.map((page) => (
              <li key={page.id}>
                <Link href={urlOf(url, page.id)}>{page.label}</Link>
              </li>
            ))}
          </ul>
        </section>
      )}
      {lacking.length > 0 && <LackingPages lacking={lacking} errors={errors} />}
      {refused.map(({ repetition: { id, label }, error }) => (
        <p key={id} role="alert" className="text-sm text-error">
          <Trans comment="Why a repeated group of fields was refused, as in: Children: A repetition holds 100 rows at most.">
            {label}: {error}
          </Trans>
        </p>
      ))}

      {changes.length === 0 ? (
        <p className={muted}>
          <Trans>You haven't changed anything yet.</Trans>
        </p>
      ) : (
        <section className="flex flex-col gap-4">
          <h3 className="font-medium text-fg">
            <Trans comment="Heading of the list of what the user corrected in their application, before they send it">
              Your changes
            </Trans>
          </h3>
          <ul className="flex flex-col gap-4 text-sm">
            {changes.map((change) => (
              <li
                key={`${change.type} ${change.type === 'answer' ? change.field.id : change.repetition.id} ${change.row}`}
                className="flex flex-col gap-1 border-l-2 border-line pl-3"
              >
                <ChangeItem change={change} />
              </li>
            ))}
          </ul>
        </section>
      )}

      {/* What the button under the step submits. */}
      <Form id={form} onSubmit={submit} className="hidden" />
    </div>
  );
}

function ChangeItem({ change }: { change: Change }) {
  const { t, i18n } = useLingui();

  if (change.type === 'answer') {
    const { field, before, after } = change;

    return (
      <>
        <span className="font-medium text-fg">{field.label}</span>
        <dl className="grid grid-cols-[max-content_1fr] gap-x-4 gap-y-1">
          <dt className={muted}>
            {t({ comment: 'Label next to the answer a field had before it was corrected', message: 'Before' })}
          </dt>
          <dd>
            <Written>{writtenAnswer(i18n, field, before)}</Written>
          </dd>
          <dt className={muted}>
            {t({ comment: 'Label next to the answer a field has once it is corrected', message: 'Now' })}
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
        <Trans comment="A correction to a repeated group of fields, as in: Children: an entry moved, and is now entry 2">
          {label}: an entry moved, and is now entry {number}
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
