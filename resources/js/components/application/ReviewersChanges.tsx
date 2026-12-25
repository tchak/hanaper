import { Trans } from '@lingui/react/macro';

import { useAnswer } from '../../useAnswer';
import type { SchemaNode } from '../schema/types';
import { muted } from '../styles';
import { AnswerChanges } from './AnswerChanges';
import { answersOf, type SentAnswers } from './answers';
import { changesForReviewers } from './changes';

/** The application as it is, and as it would be once the correction is merged, with the fields for the reviewers only. */
interface Outcome {
  nodes: SchemaNode[];
  before: SentAnswers;
  after: SentAnswers;
}

/**
 * What the correction a reviewer is about to send does to the fields for the reviewers only, which only the server
 * works out. Nothing shows while it does, nor when it does nothing to them.
 */
export function ReviewersChanges({ url }: { url: string }) {
  const { answer, hasFailed } = useAnswer<Outcome>(url);

  if (hasFailed) {
    return (
      <p role="alert" className="text-sm text-error">
        <Trans comment="In place of what the corrections of a reviewer do to the fields that only reviewers see, when it couldn't be fetched, as when the connection is lost">
          What your corrections change in the fields for reviewers only couldn't be loaded. Check your connection.
        </Trans>
      </p>
    );
  }
  if (!answer) return null;

  const { nodes, before, after } = answer.data;
  const changes = changesForReviewers(nodes, answersOf(before), answersOf(after));
  if (changes.length === 0) return null;

  return (
    <section className="flex flex-col gap-4">
      <div className="flex flex-col gap-1">
        <h3 className="font-medium text-fg">
          <Trans comment="Heading of the list of what the corrections of a reviewer change in the fields that only reviewers see, before they send them">
            In the fields for reviewers only
          </Trans>
        </h3>
        <p className={muted}>
          <Trans>These will change too once you send your corrections. The applicant won't see it.</Trans>
        </p>
      </div>
      <AnswerChanges changes={changes} />
    </section>
  );
}
