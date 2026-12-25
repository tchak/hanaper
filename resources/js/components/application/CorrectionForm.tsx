import { Trans, useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { Button } from '../Button';
import { ConfirmDialog } from '../ConfirmDialog';
import type { ChoiceOption, SchemaNode } from '../schema/types';
import { muted } from '../styles';
import type { SentAnswers } from './answers';
import { ApplicationForm } from './ApplicationForm';
import type { SentCorrection } from './changes';

/** The form of a correction, as the server sends it to either of those who make one. */
export interface CorrectedForm {
  /** Its pages, without the nodes for the reviewers. */
  nodes: SchemaNode[];
  /** The answers as they are corrected. */
  answers: SentAnswers;
  listed: Record<string, ChoiceOption[]>;
  few_options: number;
  max_rows: number;
}

interface Props {
  /** Where the application is from, above the heading. */
  origin: ReactNode;
  heading: ReactNode;
  /** What becomes of the corrections. */
  children: ReactNode;
  /** The address of the correction, which it is discarded at and sent from. */
  path: string;
  /** The address the answers are saved under. */
  answersPath: string;
  form: CorrectedForm;
  correction: SentCorrection;
  /** Where a reviewer is told what it does to the fields for them only. */
  outcomeUrl?: string;
}

/** The corrections an owner or a reviewer makes to a submitted application, until they send or discard them. */
export function CorrectionForm({ origin, heading, children, path, answersPath, form, correction, outcomeUrl }: Props) {
  const { t } = useLingui();

  return (
    <div className="flex max-w-3xl flex-col gap-6">
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-2">
          <span className={muted}>{origin}</span>
          <h1 className="text-2xl font-heading">{heading}</h1>
          <p className={`${muted} max-w-prose`}>{children}</p>
        </div>
        <ConfirmDialog
          trigger={
            <Button variant="secondary">
              <Trans comment="Button that gives up the corrections the user hasn't sent">Discard</Trans>
            </Button>
          }
          title={t`Discard your corrections?`}
          confirmLabel={t({
            comment: 'Button that confirms the corrections to an application are given up',
            message: 'Discard',
          })}
          action={path}
          method="delete"
        >
          <Trans>What you changed will be lost, and the application will stay as it is.</Trans>
        </ConfirmDialog>
      </div>

      <ApplicationForm
        path={answersPath}
        action={`${path}/merge`}
        nodes={form.nodes}
        answers={form.answers}
        listed={form.listed}
        fewOptions={form.few_options}
        maxRows={form.max_rows}
        correction={correction}
        outcomeUrl={outcomeUrl}
      />
    </div>
  );
}
