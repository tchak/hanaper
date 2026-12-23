import { Trans } from '@lingui/react/macro';
import { type ReactNode, useMemo } from 'react';

import { Card } from '../Card';
import type { SchemaNode } from '../schema/types';
import { muted } from '../styles';
import { AnswerChanges } from './AnswerChanges';
import { answersOf, type SentAnswers } from './answers';
import { DoneBy, type MergeEntry, MergeName } from './ApplicationHistory';
import { changesOf } from './changes';

/** What was merged into an application, as the server sends it. */
export interface SentChanges {
  entry: MergeEntry;
  /** The pages of the form the application answered then, with the nodes for the reviewers only for one of them. */
  nodes: SchemaNode[];
  before: SentAnswers;
  after: SentAnswers;
}

interface Props {
  /** Where the application comes from, above the heading. */
  origin: ReactNode;
  changes: SentChanges;
}

/** What a correction or a review changed of an application, on the form as it was then. */
export function MergedChanges({ origin, changes: { entry, nodes, before, after } }: Props) {
  const changes = useMemo(() => changesOf(nodes, answersOf(before), answersOf(after)), [nodes, before, after]);

  return (
    <div className="flex max-w-3xl flex-col gap-6">
      <div className="flex flex-col gap-2">
        <span className={muted}>{origin}</span>
        <h1 className="text-2xl font-heading">
          <MergeName entry={entry} />
        </h1>
        <DoneBy {...entry} />
      </div>
      <Card>
        {changes.length > 0 ? (
          <AnswerChanges changes={changes} isPast />
        ) : (
          <p className={muted}>
            <Trans comment="On the page of what a correction to an application changed, when it left every answer reading as it did, as when it only confirmed one">
              Every answer still read the same afterwards.
            </Trans>
          </p>
        )}
      </Card>
    </div>
  );
}
