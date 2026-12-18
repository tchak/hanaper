import { Trans, useLingui } from '@lingui/react/macro';
import { useMemo } from 'react';

import { muted } from '../styles';
import { holdsNodes, type SchemaNode } from '../schema/types';
import { type Answers, answerKey, answersOf, answerTo, type SentAnswers } from './answers';
import { FormPages } from './FormPages';
import { visiblePages } from './pages';
import { writtenAnswer } from './summary';
import { hiddenBy } from './visibility';

interface Props {
  /** The pages of the form, without the nodes for the reviewers. */
  nodes: SchemaNode[];
  answers: SentAnswers;
}

interface Shown {
  answers: Answers;
  hidden: Set<string>;
}

/**
 * The answers of an application that can no longer be changed, written out under the questions they answer, a page at
 * a time as the form has them. What the answers hide is left out, as the form leaves it out, and so are the notices,
 * which were said to whoever filled it in.
 */
export function AnswerSummary({ nodes, answers: sent }: Props) {
  const answers = useMemo(() => answersOf(sent), [sent]);
  const shown = { answers, hidden: useMemo(() => hiddenBy(nodes, answers), [nodes, answers]) };

  return (
    <FormPages pages={visiblePages(nodes, shown.hidden)}>
      {(page) => <Nodes nodes={page.children} row={null} depth={0} shown={shown} />}
    </FormPages>
  );
}

/** The answers as `AnswerSummary` writes them out, every page of the form one after the other, to be read whole. */
export function WholeSummary({ nodes, answers }: { nodes: SchemaNode[]; answers: Answers }) {
  const shown = { answers, hidden: useMemo(() => hiddenBy(nodes, answers), [nodes, answers]) };

  return (
    <div className="flex flex-col gap-8">
      {visiblePages(nodes, shown.hidden).map((page) => (
        <section key={page.id} className="flex flex-col gap-4">
          <h3 className="font-medium text-fg">{page.label}</h3>
          <Nodes nodes={page.children} row={null} depth={1} shown={shown} />
        </section>
      ))}
    </div>
  );
}

interface NodesProps {
  nodes: SchemaNode[];
  row: string | null;
  depth: number;
  shown: Shown;
}

/** The nodes in their order: the fields that follow each other in a list of their own, between the others. */
function Nodes({ nodes, row, depth, shown }: NodesProps) {
  const visible = nodes.filter((node) => node.type !== 'notice' && !shown.hidden.has(answerKey(node.id, row)));
  const runs: SchemaNode[][] = [];

  for (const node of visible) {
    const last = runs.at(-1);

    if (!holdsNodes(node) && last && !holdsNodes(last[0])) last.push(node);
    else runs.push([node]);
  }

  return runs.map((run) =>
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
  const heading = <Heading className="font-medium text-fg">{node.label}</Heading>;

  if (node.type !== 'repetition') {
    return (
      <section className="flex flex-col gap-4 border-l-2 border-line pl-4">
        {heading}
        <Nodes nodes={node.children} row={row} depth={depth + 1} shown={shown} />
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
            <Nodes nodes={node.children} row={entry.key} depth={depth + 1} shown={shown} />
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
