import { Trans, useLingui } from '@lingui/react/macro';
import { useId } from 'react';

import { Button } from '../Button';
import { muted } from '../styles';
import type { SchemaNode } from '../schema/types';
import { answerKey, answerTo } from './answers';
import { saysTheSame } from './changes';
import { isInMain, Written } from './CorrectionNotes';
import { actOnField } from './focus';
import { useForm } from './FormContext';
import { writtenAnswer } from './summary';

/**
 * Under a field that a choice or the start link filled in and that was changed since, what it was filled in with, and a button to go back
 * to it. It is left out where the note of a correction offers the same answer, or has the user settle a conflict.
 */
export function FilledNote({ field, row }: { field: SchemaNode; row: string | null }) {
  const { i18n } = useLingui();
  const { answers, correction, isReadOnly, answer } = useForm();
  const id = useId();
  const filled = answers.filled?.[answerKey(field.id, row)];

  if (!filled || field.read_only || saysTheSame(filled, answerTo(answers, field, row))) return null;

  if (correction) {
    const isLatest =
      (row === null || isInMain(correction.main.rows, row)) &&
      saysTheSame(filled, answerTo(correction.main, field, row));
    const isInConflict = correction.conflicts.some(
      (conflict) => conflict.type === 'answer' && conflict.field === field.id && conflict.row === row,
    );

    if (isLatest || isInConflict) return null;
  }

  return (
    <div className="flex items-start justify-between gap-4 border-l-2 border-line pl-3 text-sm">
      <div id={id} className="flex min-w-0 flex-col gap-0.5">
        <span className={muted}>
          <Trans comment="Under a field that the option picked in another field, or the link the application was started from, filled in, and that the user changed since; above the answer it was filled in with">
            This was filled in with:
          </Trans>
        </span>
        <Written>{writtenAnswer(i18n, field, filled)}</Written>
      </div>
      {!isReadOnly && (
        <Button
          variant="secondary"
          aria-describedby={`${id}-field ${id}`}
          onPress={(event) => actOnField(event, () => answer(field, row, filled))}
        >
          <Trans comment="Button under a field the user changed, which gives it back the answer it was filled in with">
            Use this answer
          </Trans>
        </Button>
      )}
      <span id={`${id}-field`} hidden>
        {field.label}
      </span>
    </div>
  );
}
