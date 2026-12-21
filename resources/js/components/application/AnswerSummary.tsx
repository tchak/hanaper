import { Trans, useLingui } from '@lingui/react/macro';
import { type ReactNode, useId, useMemo } from 'react';

import { Badge } from '../Badge';
import { Card } from '../Card';
import { muted } from '../styles';
import { SectionNumber } from '../schema/SectionNumber';
import { holdsNodes, type SchemaNode } from '../schema/types';
import { type Answers, answerKey, answersOf, answerTo, type SentAnswers } from './answers';
import { FormPages } from './FormPages';
import { shownNumbers } from './numbers';
import { visiblePages } from './pages';
import { writtenAnswer } from './summary';
import { hiddenBy } from './visibility';

interface Props {
  /** The pages of the form, with the nodes for the reviewers only when it is one of them who reads. */
  nodes: SchemaNode[];
  answers: SentAnswers;
}

interface Shown {
  answers: Answers;
  hidden: Set<string>;
  /** The numbers of the sections by their keys, for those that have one. */
  numbers: ReadonlyMap<string, string>;
}

function useShown(nodes: SchemaNode[], answers: Answers): Shown {
  return useMemo(() => {
    const hidden = hiddenBy(nodes, answers);

    return { answers, hidden, numbers: shownNumbers(nodes, answers, hidden) };
  }, [nodes, answers]);
}

/**
 * The answers of an application that can no longer be changed, written out under the questions they answer, a page at
 * a time as the form has them. What the answers hide is left out, as the form leaves it out, and so are the notices,
 * which were said to whoever filled it in. What is for the reviewers only is set apart in cards of its own.
 */
export function AnswerSummary({ nodes, answers: sent }: Props) {
  const answers = useMemo(() => answersOf(sent), [sent]);
  const shown = useShown(nodes, answers);

  return (
    <FormPages pages={visiblePages(nodes, shown.hidden)}>
      {(page) => <Nodes holder={page} row={null} depth={0} shown={shown} />}
    </FormPages>
  );
}

/** The answers as `AnswerSummary` writes them out, every page of the form one after the other, to be read whole. */
export function WholeSummary({ nodes, answers }: { nodes: SchemaNode[]; answers: Answers }) {
  const shown = useShown(nodes, answers);

  return (
    <div className="flex flex-col gap-8">
      {visiblePages(nodes, shown.hidden).map((page) => (
        <section key={page.id} className="flex flex-col gap-4">
          <h3 className="font-medium text-fg">{page.label}</h3>
          <Nodes holder={page} row={null} depth={1} shown={shown} />
        </section>
      ))}
    </div>
  );
}

interface Place {
  row: string | null;
  depth: number;
  shown: Shown;
}

/**
 * What a page or a container holds, in its order. The nodes for the reviewers only that follow each other share a card,
 * unless what holds them is for the reviewers too, and so in a card already.
 */
function Nodes({ holder, ...place }: Place & { holder: SchemaNode }) {
  const { row, shown } = place;
  const visible = holder.children.filter(
    (node) => node.type !== 'notice' && !shown.hidden.has(answerKey(node.id, row)),
  );

  return runsOf(visible, (node, next) => node.audience === next.audience).map((run) =>
    run[0].audience === holder.audience ? (
      <Run key={run[0].id} nodes={run} {...place} />
    ) : (
      <ReviewersCard key={run[0].id}>
        <Run nodes={run} {...place} />
      </ReviewersCard>
    ),
  );
}

/** The nodes in their order: the fields that follow each other in a list of their own, between the others. */
function Run({ nodes, row, depth, shown }: Place & { nodes: SchemaNode[] }) {
  return runsOf(nodes, (node, next) => !holdsNodes(node) && !holdsNodes(next)).map((run) =>
    holdsNodes(run[0]) ? (
      <Container key={run[0].id} node={run[0]} row={row} depth={depth} shown={shown} />
    ) : (
      <dl key={run[0].id} className="flex flex-col gap-3 text-sm">
        {run.map((field) => (
          <Answer key={field.id} field={field} row={row} answers={shown.answers} />
        ))}
      </dl>
    ),
  );
}

/** The nodes in their order, cut wherever one doesn't go with the next. */
function runsOf(nodes: SchemaNode[], goTogether: (node: SchemaNode, next: SchemaNode) => boolean): SchemaNode[][] {
  const runs: SchemaNode[][] = [];

  for (const node of nodes) {
    const last = runs.at(-1);

    if (last && goTogether(last[last.length - 1], node)) last.push(node);
    else runs.push([node]);
  }

  return runs;
}

/** What the applicant never sees, set apart from what they were asked. */
function ReviewersCard({ children }: { children: ReactNode }) {
  const label = useId();

  return (
    <div role="group" aria-labelledby={label}>
      <Card tone="info" className="flex flex-col gap-4">
        <p className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <span id={label}>
            <Badge tone="info">
              <Trans comment="Marks an element of a form that applicants don't see: only the reviewers of their application do">
                Reviewers only
              </Trans>
            </Badge>
          </span>
          <span className={muted}>
            <Trans comment="Next to 'Reviewers only', above the fields of an application that only its reviewers see">
              The applicant doesn't see this.
            </Trans>
          </span>
        </p>
        {children}
      </Card>
    </div>
  );
}

function Answer({ field, row, answers }: { field: SchemaNode; row: string | null; answers: Answers }) {
  const { i18n } = useLingui();
  const written = writtenAnswer(i18n, field, answerTo(answers, field, row));

  return (
    <div className="grid gap-1 sm:grid-cols-[minmax(0,1fr)_minmax(0,2fr)] sm:gap-6">
      <dt className="text-fg-muted">{field.label}</dt>
      <dd className="wrap-anywhere whitespace-pre-line text-fg">
        {written ?? (
          <span className="text-fg-subtle italic">
            <Trans comment="In the summary of a submitted application, in place of the answer to a field left blank">
              Not answered
            </Trans>
          </span>
        )}
      </dd>
    </div>
  );
}

function Container({ node, row, depth, shown }: { node: SchemaNode; row: string | null; depth: number; shown: Shown }) {
  const Heading = depth === 0 ? 'h3' : 'h4';
  const heading = (
    <Heading className="font-medium text-fg">
      <SectionNumber number={shown.numbers.get(answerKey(node.id, row))} />
      {node.label}
    </Heading>
  );

  if (node.type !== 'repetition') {
    return (
      <section className="flex flex-col gap-4 border-l-2 border-line pl-4">
        {heading}
        <Nodes holder={node} row={row} depth={depth + 1} shown={shown} />
      </section>
    );
  }

  const rows = shown.answers.rows[node.id] ?? [];
  const count = rows.length;

  return (
    <section className="flex flex-col gap-4">
      {heading}
      {rows.map((entry, index) => {
        const number = index + 1;

        return (
          <div key={entry.key} className="flex flex-col gap-3 rounded-control border border-line p-4">
            <p className="text-sm font-medium text-fg-muted">
              <Trans comment="Heading of one of the entries of a repeated group of fields, such as one child of a list of children">
                Entry {number} of {count}
              </Trans>
            </p>
            <Nodes holder={node} row={entry.key} depth={depth + 1} shown={shown} />
          </div>
        );
      })}
      {count === 0 && (
        <p className={muted}>
          <Trans comment="In the summary of a submitted application, under a repeated group of fields that was given no entry">
            No entries.
          </Trans>
        </p>
      )}
    </section>
  );
}
