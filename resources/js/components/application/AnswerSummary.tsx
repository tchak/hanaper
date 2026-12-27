import { Trans, useLingui } from '@lingui/react/macro';
import { type ReactNode, useEffect, useId, useMemo, useRef } from 'react';

import { Badge } from '../Badge';
import { Card } from '../Card';
import { muted } from '../styles';
import { SectionNumber } from '../schema/SectionNumber';
import { holdsNodes, type SchemaNode } from '../schema/types';
import { AnswerVersions } from './AnswerVersions';
import { type Answers, answerKey, answersOf, answerTo, type SentAnswers } from './answers';
import { FormPages } from './FormPages';
import { shownNumbers } from './numbers';
import { visiblePages } from './pages';
import { writtenAnswer } from './summary';
import { hiddenBy } from './visibility';
import { landing } from './focus';

interface Props {
  /** The pages of the form, with the nodes for the reviewers only when it is one of them who reads. */
  nodes: SchemaNode[];
  answers: SentAnswers;
  /** What a card of what is for the reviewers only is answered from, given the key of the card. */
  cardAction?: (card: string) => ReactNode;
  history?: AnswerHistory;
}

/** The answers that were changed since the application was submitted, whose earlier versions can be asked for. */
export interface AnswerHistory {
  /** The address of the application, for whoever reads. */
  path: string;
  /** The keys of the answers. */
  changed: string[];
}

/** What stands in the summary for what the reviewers answer in it. */
export interface Fillable {
  /** What a card of nodes for the reviewers only holds, in place of their answers. */
  card: (nodes: SchemaNode[], row: string | null, depth: number) => ReactNode;
  /** What there is to say of the rows of a repetition, ahead of them. */
  rows: (repetition: SchemaNode) => ReactNode;
  /** Told of each card once it is on the page. */
  onCardShown: (card: string, element: HTMLElement) => void;
}

/** The answers with what they show, which a form that is being filled in has worked out already. */
export interface ShownAnswers {
  answers: Answers;
  hidden: Set<string>;
  /** The numbers of the sections by their keys, for those that have one. */
  numbers: ReadonlyMap<string, string>;
}

interface Shown extends ShownAnswers {
  cardAction?: Props['cardAction'];
  history?: AnswerHistory;
  fillable?: Fillable;
}

function useShown(nodes: SchemaNode[], answers: Answers): ShownAnswers {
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
export function AnswerSummary({ nodes, answers: sent, cardAction, history }: Props) {
  const answers = useMemo(() => answersOf(sent), [sent]);
  const shown = useShown(nodes, answers);

  return (
    <FormPages pages={visiblePages(nodes, shown.hidden)}>
      {(page) => <Nodes holder={page} row={null} depth={0} shown={{ ...shown, cardAction, history }} />}
    </FormPages>
  );
}

/** The answers as `AnswerSummary` writes them out, but for what is for the reviewers only, which is there to answer. */
export function FillableSummary({
  nodes,
  shown,
  invalid,
  fillable,
}: {
  nodes: SchemaNode[];
  shown: ShownAnswers;
  /** The ids of the pages that hold something to settle. */
  invalid: string[];
  fillable: Fillable;
}) {
  return (
    <FormPages pages={visiblePages(nodes, shown.hidden)} invalid={invalid}>
      {(page) => <Nodes holder={page} row={null} depth={0} shown={{ ...shown, fillable }} />}
    </FormPages>
  );
}

/** The answers as `AnswerSummary` writes them out, every page of the form one after the other, to be read whole. */
export function WholeSummary({ nodes, shown }: { nodes: SchemaNode[]; shown: ShownAnswers }) {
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
  const { row, depth, shown } = place;
  const visible = holder.children.filter((node) => !shown.hidden.has(answerKey(node.id, row)));
  const read = visible.filter((node) => node.type !== 'notice');

  return runsOf(read, (node, next) => node.audience === next.audience).map((run) => {
    if (run[0].audience === holder.audience) return <Run key={run[0].id} nodes={run} {...place} />;

    const card = answerKey(run[0].id, row);

    return (
      <ReviewersCard
        key={run[0].id}
        card={card}
        action={shown.cardAction?.(card)}
        onShown={shown.fillable?.onCardShown}
      >
        {shown.fillable ? shown.fillable.card(withNotices(run, visible), row, depth) : <Run nodes={run} {...place} />}
      </ReviewersCard>
    );
  });
}

/** The nodes with the notices for the same audience that are next to them, which say how to answer them. */
function withNotices(run: SchemaNode[], visible: SchemaNode[]): SchemaNode[] {
  const isTheirs = (node: SchemaNode) =>
    run.includes(node) || (node.type === 'notice' && node.audience === run[0].audience);
  let [start, end] = [visible.indexOf(run[0]), visible.indexOf(run[run.length - 1])];
  while (start > 0 && isTheirs(visible[start - 1])) start -= 1;
  while (end < visible.length - 1 && isTheirs(visible[end + 1])) end += 1;

  return visible.slice(start, end + 1).filter(isTheirs);
}

/** The nodes in their order: the fields that follow each other in a list of their own, between the others. */
function Run({ nodes, row, depth, shown }: Place & { nodes: SchemaNode[] }) {
  return runsOf(nodes, (node, next) => !holdsNodes(node) && !holdsNodes(next)).map((run) =>
    holdsNodes(run[0]) ? (
      <Container key={run[0].id} node={run[0]} row={row} depth={depth} shown={shown} />
    ) : (
      <dl key={run[0].id} className="flex flex-col gap-3 text-sm">
        {run.map((field) => (
          <Answer key={field.id} field={field} row={row} shown={shown} />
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
function ReviewersCard({
  card,
  action,
  onShown,
  children,
}: {
  card: string;
  action?: ReactNode;
  onShown?: Fillable['onCardShown'];
  children: ReactNode;
}) {
  const label = useId();
  const element = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (element.current) onShown?.(card, element.current);
  }, [card, onShown]);

  return (
    // Focused when the reviewer comes to answer from it.
    <div ref={element} role="group" aria-labelledby={label} tabIndex={-1} className="scroll-mt-4 outline-none">
      <Card tone="info" className="flex flex-col gap-4">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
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
          {action && <div className="ml-auto">{action}</div>}
        </div>
        {children}
      </Card>
    </div>
  );
}

function Answer({ field, row, shown }: { field: SchemaNode; row: string | null; shown: Shown }) {
  const { i18n } = useLingui();
  const { answers, history } = shown;
  const key = answerKey(field.id, row);
  const written = writtenAnswer(i18n, field, answerTo(answers, field, row));

  return (
    <div className="grid gap-1 sm:grid-cols-[minmax(0,1fr)_minmax(0,2fr)] sm:gap-6">
      <dt className="text-fg-muted">{field.label}</dt>
      <dd className="flex items-start justify-between gap-4 text-fg">
        <span className="min-w-0 wrap-anywhere whitespace-pre-line">
          {written ?? (
            <span className="text-fg-subtle italic">
              <Trans comment="In the summary of a submitted application, in place of the answer to a field left blank">
                Not answered
              </Trans>
            </span>
          )}
        </span>
        {history?.changed.includes(key) && (
          <span className="-my-1.5 flex shrink-0">
            <AnswerVersions label={field.label} url={`${history.path}/answers/${key}/versions`} />
          </span>
        )}
      </dd>
    </div>
  );
}

function Container({ node, row, depth, shown }: { node: SchemaNode; row: string | null; depth: number; shown: Shown }) {
  const label = useId();
  const Heading = depth === 0 ? 'h3' : 'h4';
  const heading = (
    <Heading className="font-medium text-fg">
      <SectionNumber number={shown.numbers.get(answerKey(node.id, row))} />
      {node.label}
    </Heading>
  );

  if (node.type === 'field_set') {
    return (
      <div role="group" aria-labelledby={label} className="flex flex-col gap-3 rounded-control border border-line p-4">
        <p id={label} className="text-sm font-medium text-fg">
          {node.label}
        </p>
        <Nodes holder={node} row={row} depth={depth} shown={shown} />
      </div>
    );
  }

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
    <section data-repetition tabIndex={shown.fillable && -1} className={`flex flex-col gap-4 ${landing}`}>
      {heading}
      {shown.fillable?.rows(node)}
      {rows.map((entry, index) => {
        const number = index + 1;

        return (
          <div
            key={entry.key}
            data-row={entry.key}
            tabIndex={shown.fillable && -1}
            className={`flex flex-col gap-3 rounded-control border border-line p-4 ${landing}`}
          >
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
