import { usePage } from '@inertiajs/react';
import { Plural, Trans, useLingui } from '@lingui/react/macro';
import { type FormEvent, useRef, useState } from 'react';
import { Form } from 'react-aria-components';

import { Button } from '../Button';
import { Link } from '../Link';
import { Select, type SelectOption } from '../Select';
import { muted } from '../styles';
import type { SchemaNode } from '../schema/types';
import type { Answers } from './answers';
import { WholeSummary } from './AnswerSummary';
import { type Lack, urlOf } from './pages';

/** What the draft is submitted to, and whether it can be. */
export interface Submission {
  /** The repository's teams, one of which the draft is submitted to. */
  teams: SelectOption[];
  /** False once the repository is closed, which keeps a draft from being submitted. */
  acceptsApplications: boolean;
}

interface Props {
  nodes: SchemaNode[];
  answers: Answers;
  /** The pages that lack something, each with what it lacks. */
  lacking: { page: SchemaNode; lacks: Lack[] }[];
  /** Why the server refused the submission, by field. */
  errors: Record<string, string>;
  submission: Submission;
  /** Submits the draft to the team, once what it lacks is told. Settles once the server answered, or nothing was sent. */
  onSubmit: (team: string) => Promise<void>;
}

/**
 * The step after the pages of a form, from which its draft is submitted: what its pages lack, its answers to be read
 * whole before what can't be undone, and the team to submit it to.
 */
export function ReviewStep({ nodes, answers, lacking, errors, submission, onSubmit }: Props) {
  const { t } = useLingui();
  const lacks = useRef<HTMLHeadingElement>(null);
  // A repository with a single team leaves nothing to choose.
  const [team, setTeam] = useState(submission.teams.length === 1 ? submission.teams[0].id : null);
  const [isTeamMissing, setIsTeamMissing] = useState(false);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const teamError =
    errors.team_id ??
    (isTeamMissing
      ? t({
          comment: 'Under the field that picks the team an application is submitted to, when none was picked',
          message: 'Choose the team to submit your application to.',
        })
      : undefined);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();

    // What the pages lack is shown above: nothing is sent.
    if (lacking.length > 0) {
      lacks.current?.focus();
      return;
    }
    if (team === null) {
      setIsTeamMissing(true);
      return;
    }

    setIsSubmitting(true);
    await onSubmit(team);
    setIsSubmitting(false);
  }

  return (
    <div className="flex flex-col gap-8">
      {lacking.length > 0 && (
        <section className="flex flex-col gap-3 rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg">
          <h3 ref={lacks} tabIndex={-1} className="font-medium outline-none">
            <Trans comment="Heading of the list of the pages of an application form that still lack answers, before it is submitted">
              Some pages are not complete
            </Trans>
          </h3>
          <ul className="flex flex-col gap-3">
            {lacking.map(({ page, lacks: missing }) => (
              <li key={page.id} className="flex flex-col gap-1">
                <PageLink page={page} />
                <ul className="flex list-disc flex-col gap-0.5 pl-5">
                  {missing.map((lack) => (
                    <li key={lack.field.id}>
                      <LackOf lack={lack} refusal={errors[lack.field.id]} />
                    </li>
                  ))}
                </ul>
              </li>
            ))}
          </ul>
        </section>
      )}

      <WholeSummary nodes={nodes} answers={answers} />

      {!submission.acceptsApplications ? (
        <p className={muted}>
          <Trans>This repository is closed and no longer accepts applications.</Trans>
        </p>
      ) : submission.teams.length === 0 ? (
        <p className={muted}>
          <Trans>This application can't be submitted yet: the repository has no team to review it.</Trans>
        </p>
      ) : (
        <Form onSubmit={submit} validationBehavior="aria" className="flex flex-col gap-4 border-t border-line pt-6">
          <Select
            label={t({
              comment: 'Label of the field that picks the team an application is submitted to',
              message: 'Team',
            })}
            placeholder={t({
              comment: 'Placeholder of the field that picks the team an application is submitted to',
              message: 'Choose a team',
            })}
            description={t`Choose the team that will review your application.`}
            options={submission.teams}
            selectedKey={team}
            onSelectionChange={(key) => {
              setTeam(key === null ? null : String(key));
              setIsTeamMissing(false);
            }}
            isInvalid={teamError !== undefined}
            isRequired
          />
          {teamError && (
            <p role="alert" className="text-sm text-error">
              {teamError}
            </p>
          )}
          <p className={muted}>
            <Trans>Once submitted, an application can't go back to being a draft.</Trans>
          </p>
          <div>
            <Button type="submit" isPending={isSubmitting}>
              <Trans comment="Button at the end of an application form that sends it, as for a job or a grant">
                Submit
              </Trans>
            </Button>
          </div>
        </Form>
      )}
    </div>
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
  const { t } = useLingui();
  const isDate = field.type === 'date' || field.type === 'datetime';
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
      message: 'is too long',
    }),
    positive: t({
      comment: 'What is wrong with the answer to a field of an application form',
      message: "can't be negative",
    }),
    min: isDate
      ? t({ comment: 'What is wrong with a date answered to a field of an application form', message: 'is too early' })
      : t({
          comment: 'What is wrong with a number answered to a field of an application form',
          message: 'is too small',
        }),
    max: isDate
      ? t({ comment: 'What is wrong with a date answered to a field of an application form', message: 'is too late' })
      : t({
          comment: 'What is wrong with a number answered to a field of an application form',
          message: 'is too large',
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
