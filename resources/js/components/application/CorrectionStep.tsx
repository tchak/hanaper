import { usePage } from '@inertiajs/react';
import { Trans } from '@lingui/react/macro';
import type { FormEvent } from 'react';
import { Form } from 'react-aria-components';

import { Link } from '../Link';
import { muted } from '../styles';
import type { SchemaNode } from '../schema/types';
import { AnswerChanges } from './AnswerChanges';
import type { Change } from './changes';
import { type Lack, urlOf } from './pages';
import { ReviewersChanges } from './ReviewersChanges';
import { LackingPages } from './ReviewStep';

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
  /** Where a reviewer is told what it does to the fields for them only, once what it changes is saved. */
  outcomeUrl: string | null;
  onSubmit: () => void;
}

/** The step after the pages of a correction, from which it is sent: what it changes, and what keeps it from being sent. */
export function CorrectionStep({ form, changes, inConflict, lacking, errors, refused, outcomeUrl, onSubmit }: Props) {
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
          <AnswerChanges changes={changes} />
        </section>
      )}
      {outcomeUrl && changes.length > 0 && <ReviewersChanges url={outcomeUrl} />}

      {/* What the button under the step submits. */}
      <Form id={form} onSubmit={submit} className="hidden" />
    </div>
  );
}
