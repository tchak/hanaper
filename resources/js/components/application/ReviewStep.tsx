import { usePage } from '@inertiajs/react';
import { plural } from '@lingui/core/macro';
import { Plural, Trans, useLingui } from '@lingui/react/macro';
import type { FormEvent, ReactNode } from 'react';
import { Form } from 'react-aria-components';

import { Link } from '../Link';
import { muted } from '../styles';
import { dateAsWritten } from '../schema/dates';
import type { SchemaNode } from '../schema/types';
import { quantity } from '../schema/units';
import { type ShownAnswers, WholeSummary } from './AnswerSummary';
import { ConfirmAddress } from './ConfirmAddress';
import { type Lack, type Lacking, urlOf } from './pages';

/** Whether the draft can be submitted. */
export interface Submission {
  /** Whether the repository has a default team, which the draft is submitted to. */
  hasDefaultTeam: boolean;
  /** False once the repository is closed, unless it still takes the drafts it has. */
  acceptsSubmissions: boolean;
  /** Whether the user confirmed their email address, which only submitting the draft takes. */
  hasConfirmedEmail: boolean;
  /** Whether the application can still be corrected once it is submitted, until its review starts. */
  allowsCorrections: boolean;
}

/** Whether the draft can be submitted at all, whatever its answers: else the step says why not. */
export function isSubmittable({ hasDefaultTeam, acceptsSubmissions, hasConfirmedEmail }: Submission) {
  return acceptsSubmissions && hasDefaultTeam && hasConfirmedEmail;
}

interface Props {
  /** The address of the application. */
  path: string;
  /** The id of its form, which the button that submits it, under the step, names. */
  form: string;
  nodes: SchemaNode[];
  shown: ShownAnswers;
  /** The pages that lack something, each with what it lacks. */
  lacking: Lacking[];
  /** Why the server refused the submission, by field. */
  errors: Record<string, string>;
  submission: Submission;
  /** Submits the draft. It isn't asked to while the pages lack something, which keeps it from being sent. */
  onSubmit: () => void;
}

/**
 * The step after the pages of a form, from which its draft is submitted: what its pages lack, and its answers to be
 * read whole before what can't be undone.
 */
export function ReviewStep({ path, form, nodes, shown, lacking, errors, submission, onSubmit }: Props) {
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    onSubmit();
  }

  return (
    <div className="flex flex-col gap-8">
      {lacking.length > 0 ? (
        <LackingPages lacking={lacking} errors={errors} />
      ) : (
        isSubmittable(submission) && (
          <p
            role="note"
            className="rounded-box border border-info-line bg-info-soft px-4 py-3 text-sm text-info-soft-fg"
          >
            {submission.allowsCorrections ? (
              <Trans>Once submitted, an application can't go back to being a draft.</Trans>
            ) : (
              <Trans>Check your answers: once submitted, this application can't be corrected.</Trans>
            )}
          </p>
        )
      )}

      <WholeSummary nodes={nodes} shown={shown} />

      {!submission.acceptsSubmissions ? (
        <p className={muted}>
          <Trans>This repository is closed and no longer accepts applications.</Trans>
        </p>
      ) : !submission.hasDefaultTeam ? (
        <p className={muted}>
          <Trans>This application can't be submitted yet: the repository has no team to review it.</Trans>
        </p>
      ) : !submission.hasConfirmedEmail ? (
        <ConfirmAddress path={path} />
      ) : (
        // What the button under the step submits. The draft goes to the repository's default team.
        <Form id={form} onSubmit={submit} />
      )}
    </div>
  );
}

/** The pages that lack something, each with what it lacks and a link to it. */
export function LackingPages({
  lacking,
  errors,
  heading,
}: Pick<Props, 'lacking' | 'errors'> & {
  /** What the list is of, for one that isn't of what a form lacks before it is submitted. */
  heading?: ReactNode;
}) {
  return (
    <section className="flex flex-col gap-3 rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg">
      <h3 className="font-medium">
        {heading ?? (
          <Trans comment="Heading of the list of the pages of an application form that still lack answers, before it is submitted">
            Some pages are not complete
          </Trans>
        )}
      </h3>
      <ul className="flex flex-col gap-3">
        {lacking.map(({ page, lacks }) => (
          <li key={page.id} className="flex flex-col gap-1">
            <PageLink page={page} />
            <ul className="flex list-disc flex-col gap-0.5 pl-5">
              {lacks.map((lack) => (
                <li key={lack.field.id}>
                  <LackOf lack={lack} refusal={errors[lack.field.id]} />
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ul>
    </section>
  );
}

function PageLink({ page }: { page: SchemaNode }) {
  const { url } = usePage();

  return (
    <Link href={urlOf(url, page.id)} className="self-start">
      {page.label}
    </Link>
  );
}

/** What a field lacks, in words: what the server said of it, or else what the form's rules tell. */
function LackOf({ lack: { field, lacks, rows }, refusal }: { lack: Lack; refusal: string | undefined }) {
  const { t, i18n } = useLingui();
  const isDate = field.type === 'date' || field.type === 'datetime';
  const written = (bound: SchemaNode['min']) =>
    typeof bound === 'number'
      ? quantity(i18n, bound, field.unit ?? null)
      : typeof bound === 'string'
        ? dateAsWritten(i18n, bound)
        : '';
  const [least, most] = [written(field.min), written(field.max)];
  const reasons = {
    required:
      field.type === 'boolean'
        ? t({
            comment: 'What a switch of an application form lacks before it is submitted',
            message: 'has to be switched on',
          })
        : t({
            comment: 'What a field of an application form lacks before it is submitted',
            message: 'has to be answered',
          }),
    max_length: t({
      comment: 'What is wrong with the answer to a field of an application form',
      message: plural(field.max_length ?? 0, {
        one: "can't be more than # character long",
        other: "can't be more than # characters long",
      }),
    }),
    positive: t({
      comment: 'What is wrong with the answer to a field of an application form',
      message: "can't be negative",
    }),
    min: isDate
      ? t({
          comment: 'What is wrong with a date answered to a field of an application form',
          message: `can't be before ${least}`,
        })
      : t({
          comment: 'What is wrong with a number answered to a field of an application form',
          message: `can't be less than ${least}`,
        }),
    max: isDate
      ? t({
          comment: 'What is wrong with a date answered to a field of an application form',
          message: `can't be after ${most}`,
        })
      : t({
          comment: 'What is wrong with a number answered to a field of an application form',
          message: `can't be more than ${most}`,
        }),
    past: t({
      comment: 'What is wrong with a date answered to a field of an application form',
      message: 'is in the future',
    }),
    saving: t({
      comment: 'What is wrong with the answer to a field of an application form, which the server refused to save',
      message: "couldn't be saved",
    }),
  };
  const { label } = field;
  const reason = lacks === 'saving' ? reasons.saving : (refusal ?? reasons[lacks]);

  return rows > 1 ? (
    <Plural
      comment="What a field repeated in each entry of a group lacks, as in: First name: has to be answered, in 3 entries"
      value={rows}
      one={`${label}: ${reason}, in # entry`}
      other={`${label}: ${reason}, in # entries`}
    />
  ) : (
    <Trans comment="What a field of an application form lacks, as in: Name: has to be answered">
      {label}: {reason}
    </Trans>
  );
}
