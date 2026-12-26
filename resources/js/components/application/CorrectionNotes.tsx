import { Trans, useLingui } from '@lingui/react/macro';
import { type ReactNode, useId, useRef, useState } from 'react';
import { flushSync } from 'react-dom';

import { Button } from '../Button';
import { muted } from '../styles';
import type { SchemaNode } from '../schema/types';
import { answerKey, answerTo } from './answers';
import { actOnField, actOnRow, landing } from './focus';
import { answersInRow, type Conflict, type FieldAnswer, saysTheSame } from './changes';
import { useForm } from './FormContext';
import { writtenAnswer } from './summary';

/**
 * Under a field of a correction, what the latest version answers when the correction changes it, and a button to go
 * back to it. When it was changed meanwhile, the user has to choose between the two.
 */
export function AnswerNote({ field, row }: { field: SchemaNode; row: string | null }) {
  const { i18n } = useLingui();
  const { correction, answers, isReadOnly, answer, revertAnswer } = useForm();
  const id = useId();
  const isInConflict = correction?.conflicts.some(
    (conflict) => conflict.type === 'answer' && conflict.field === field.id && conflict.row === row,
  );

  if (!correction || (row !== null && !isInMain(correction.main.rows, row))) return null;

  const latest = answerTo(correction.main, field, row);
  const mine = answerTo(answers, field, row);
  const written = writtenAnswer(i18n, field, latest);

  if (isInConflict) {
    return (
      <ConflictBox
        label={field.label}
        actions={
          <>
            <Button
              variant="secondary"
              isDisabled={isReadOnly}
              onPress={(event) => actOnField(event, () => answer(field, row, mine))}
            >
              <Trans comment="Button that keeps the answer the user corrected, over the one somebody else gave meanwhile">
                Keep mine
              </Trans>
            </Button>
            <Button
              variant="secondary"
              isDisabled={isReadOnly}
              onPress={(event) => actOnField(event, () => revertAnswer(field, row))}
            >
              <Trans comment="Button that takes the answer somebody else gave meanwhile, over the one the user corrected">
                Use the latest
              </Trans>
            </Button>
          </>
        }
      >
        <p>
          <Trans>Somebody else changed this answer meanwhile. The latest is:</Trans>
        </p>
        <Written>{written}</Written>
      </ConflictBox>
    );
  }

  if (saysTheSame(latest, mine)) return null;

  return (
    <div className="flex items-start justify-between gap-4 border-l-2 border-primary pl-3 text-sm">
      <div id={id} className="flex min-w-0 flex-col gap-0.5">
        <span className={muted}>
          <Trans comment="Under a field the user corrected, above the answer it had">You changed this from:</Trans>
        </span>
        <Written>{written}</Written>
      </div>
      {!isReadOnly && !field.read_only && (
        <Button
          variant="secondary"
          aria-describedby={`${id}-field ${id}`}
          onPress={(event) => actOnField(event, () => revertAnswer(field, row))}
        >
          <Trans comment="Button under a field the user corrected, which gives it back the answer it had">Undo</Trans>
        </Button>
      )}
      <span id={`${id}-field`} hidden>
        {field.label}
      </span>
    </div>
  );
}

/** The conflicts over the rows of a repetition, each to be settled one way or the other. */
export function RowConflicts({ repetition }: { repetition: SchemaNode }) {
  const { audience, correction, answers, hiddenInMain, isReadOnly, ...form } = useForm();

  return correction?.conflicts.map((conflict) => {
    if (conflict.type === 'answer' || conflict.repetition !== repetition.id) return null;

    const { row } = conflict;
    const [mine, latest] = [answers.rows, correction.main.rows].map((rows) =>
      rows[repetition.id]?.find(({ key }) => key === row),
    );

    switch (conflict.type) {
      case 'row_deleted':
        return (
          <ConflictBox
            key={row}
            label={repetition.label}
            actions={
              <>
                {/* A reviewer who answered in an entry of the applicant's has no say in whether it is there. */}
                {repetition.audience === audience && (
                  <Button
                    variant="secondary"
                    isDisabled={isReadOnly}
                    onPress={(event) => actOnRow(event, row, () => form.restoreDeletedRow(conflict))}
                  >
                    <Trans comment="Button that puts back an entry somebody else removed while the user changed it">
                      Put it back
                    </Trans>
                  </Button>
                )}
                <Button
                  variant="secondary"
                  isDisabled={isReadOnly}
                  onPress={(event) => actOnRow(event, row, () => form.revertRow(repetition, row))}
                >
                  <Trans comment="Button that accepts that an entry the user changed was removed by somebody else">
                    Leave it removed
                  </Trans>
                </Button>
              </>
            }
          >
            <p>
              <Trans>An entry you changed was removed meanwhile:</Trans>
            </p>
            <RowSummary answers={answersOfDeleted(repetition, conflict)} />
          </ConflictBox>
        );
      case 'row_changed':
        return (
          <ConflictBox
            key={row}
            label={repetition.label}
            actions={
              <>
                <Button
                  variant="secondary"
                  isDisabled={isReadOnly}
                  onPress={(event) => actOnRow(event, row, () => form.removeRow(repetition, row))}
                >
                  <Trans comment="Button that removes an entry again, which somebody else changed after the user removed it">
                    Remove it anyway
                  </Trans>
                </Button>
                <Button
                  variant="secondary"
                  isDisabled={isReadOnly}
                  onPress={(event) => actOnRow(event, row, () => form.revertRow(repetition, row))}
                >
                  <Trans comment="Button that keeps an entry the user had removed, as somebody else changed it since">
                    Keep it
                  </Trans>
                </Button>
              </>
            }
          >
            <p>
              <Trans>An entry you removed was changed meanwhile. It is now:</Trans>
            </p>
            <RowSummary answers={answersInRow(repetition, row, correction.main, hiddenInMain)} />
          </ConflictBox>
        );
      case 'row_moved':
        return (
          mine &&
          latest && (
            <ConflictBox
              key={row}
              label={repetition.label}
              actions={
                <>
                  <Button
                    variant="secondary"
                    isDisabled={isReadOnly}
                    onPress={(event) => actOnRow(event, row, () => form.placeRow(repetition, row, mine.position))}
                  >
                    <Trans comment="Button that keeps an entry where the user moved it, over where somebody else did">
                      Keep my order
                    </Trans>
                  </Button>
                  <Button
                    variant="secondary"
                    isDisabled={isReadOnly}
                    onPress={(event) => actOnRow(event, row, () => form.placeRow(repetition, row, latest.position))}
                  >
                    <Trans comment="Button that puts an entry where somebody else moved it, over where the user did">
                      Use the latest order
                    </Trans>
                  </Button>
                </>
              }
            >
              <p>
                <Trans>An entry you moved was moved elsewhere meanwhile:</Trans>
              </p>
              <RowSummary answers={answersInRow(repetition, row, correction.main, hiddenInMain)} />
            </ConflictBox>
          )
        );
    }
  });
}

/** The rows of the latest version that the correction removes, which can each be put back as they were. */
export function RemovedRows({ repetition, lastRemoved }: { repetition: SchemaNode; lastRemoved: string | null }) {
  const { correction, answers, hiddenInMain, isReadOnly, revertRow } = useForm();
  const id = useId();
  const kept = new Set((answers.rows[repetition.id] ?? []).map((row) => row.key));
  const inConflict = new Set(correction?.conflicts.map((conflict) => conflict.row));

  return (correction?.main.rows[repetition.id] ?? [])
    .filter(({ key }) => !kept.has(key) && !inConflict.has(key))
    .map(({ key }) => (
      <div key={key} className="flex items-start justify-between gap-4 border-l-2 border-primary pl-3 text-sm">
        <div id={`${id}-${key}`} className="flex min-w-0 flex-col gap-0.5">
          <span className={muted}>
            <Trans comment="In a repeated group of fields the user corrects, above what an entry they removed held">
              You removed this entry:
            </Trans>
          </span>
          <RowSummary answers={answersInRow(repetition, key, correction?.main ?? answers, hiddenInMain)} />
        </div>
        {!isReadOnly && (
          <Button
            variant="secondary"
            // The button that removed the entry went with it.
            autoFocus={key === lastRemoved}
            aria-describedby={`${id}-${key}`}
            onPress={(event) => actOnRow(event, key, () => revertRow(repetition, key))}
          >
            <Trans comment="Button that puts back an entry the user removed, as it was">Put back</Trans>
          </Button>
        )}
      </div>
    ));
}

/** What a row holds, on a line, which tells it from the others. */
export function RowSummary({ answers }: { answers: FieldAnswer[] }) {
  const { i18n } = useLingui();
  const written = answers.map(({ field, shown }) => writtenAnswer(i18n, field, shown)).filter(Boolean);

  return <Written>{written.length > 0 ? written.join(' · ') : null}</Written>;
}

/** An answer as it is read, which a long one is cut short of until it is asked for whole. */
export function Written({ children }: { children: string | null }) {
  const [isWhole, setIsWhole] = useState(false);
  const text = useRef<HTMLSpanElement>(null);

  if (children === null) {
    return (
      <span className="text-fg-subtle italic">
        <Trans comment="In place of the answer a field had before it was corrected, or has since, when it has none">
          No answer
        </Trans>
      </span>
    );
  }

  // Cut between characters: an emoji is two units of a string.
  const characters = Array.from(children);
  const isLong = characters.length > 200;

  return (
    <span ref={text} tabIndex={isWhole ? -1 : undefined} className={`wrap-anywhere whitespace-pre-line ${landing}`}>
      {isLong && !isWhole ? `${characters.slice(0, 200).join('')}… ` : children}
      {isLong && !isWhole && (
        <Button
          variant="secondary"
          onPress={() => {
            flushSync(() => setIsWhole(true));
            // The button went.
            text.current?.focus();
          }}
        >
          <Trans comment="Button after the beginning of a long answer, which shows all of it">Show it all</Trans>
        </Button>
      )}
    </span>
  );
}

function ConflictBox({
  label,
  children,
  actions,
}: {
  /** The field or the repetition it is about. */
  label: string;
  children: ReactNode;
  actions: ReactNode;
}) {
  return (
    <div
      role="group"
      aria-label={label}
      className="flex flex-col gap-3 rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg"
    >
      <div className="flex flex-col gap-1">{children}</div>
      <div className="flex flex-wrap gap-2">{actions}</div>
    </div>
  );
}

function answersOfDeleted(repetition: SchemaNode, conflict: Extract<Conflict, { type: 'row_deleted' }>): FieldAnswer[] {
  const { row } = conflict;
  const values = Object.fromEntries(
    Object.entries(conflict.values).map(([field, shown]) => [answerKey(field, row), shown]),
  );

  return answersInRow(repetition, row, { values, rows: {} }, new Set());
}

export function isInMain(rows: Record<string, { key: string }[]>, row: string): boolean {
  return Object.values(rows).some((list) => list.some(({ key }) => key === row));
}
