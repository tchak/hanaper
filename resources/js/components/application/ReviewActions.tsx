import { Trans, useLingui } from '@lingui/react/macro';
import type { ComponentProps } from 'react';

import { Button } from '../Button';
import { ConfirmDialog } from '../ConfirmDialog';
import { Form } from '../Form';
import { TextField } from '../TextField';
import { DecisionDialog } from './DecisionDialog';

/** Where a reviewer can take an application from the state it is in. */
export interface ReviewMoves {
  start_review: boolean;
  cancel_review: boolean;
  decide: boolean;
  reopen_review: boolean;
}

interface Props {
  /** The address of the application, under the repository it was submitted to. */
  path: string;
  /** The address of the applicant, who the application is named after. */
  email: string;
  can: ReviewMoves;
  /** Whether the reviewer has corrections they haven't sent, which the start of the review discards. */
  hasCorrection: boolean;
  /** What the answers of the application lack, and whether the reviewer has some they haven't submitted. */
  decision: Pick<ComponentProps<typeof DecisionDialog>, 'missing' | 'problems' | 'hasAssessment'>;
}

/** The buttons that move an application through its review. */
export function ReviewActions({ path, email, can, hasCorrection, decision }: Props) {
  const { t } = useLingui();

  return (
    <>
      {can.start_review && hasCorrection && (
        <ConfirmDialog
          trigger={
            <Button>
              <Trans comment="Button that puts a submitted application under review">Start review</Trans>
            </Button>
          }
          title={t`Start the review without your corrections?`}
          confirmLabel={t({
            comment:
              "Button that confirms the review of an application starts, which discards the reviewer's corrections",
            message: 'Discard and start review',
          })}
          action={`${path}/review`}
          method="post"
        >
          <Trans>
            You have corrections that you haven't sent. Starting the review discards them. To keep them, send them
            first.
          </Trans>
        </ConfirmDialog>
      )}
      {can.start_review && !hasCorrection && (
        <Form action={`${path}/review`} method="post">
          {({ processing }) => (
            <Button type="submit" isPending={processing}>
              <Trans comment="Button that puts a submitted application under review">Start review</Trans>
            </Button>
          )}
        </Form>
      )}
      {can.cancel_review && (
        <Form action={`${path}/review`} method="delete">
          {({ processing }) => (
            <Button type="submit" variant="secondary" isPending={processing}>
              <Trans comment="Button that takes an application under review back to submitted">Cancel review</Trans>
            </Button>
          )}
        </Form>
      )}
      {can.decide && <DecisionDialog action={`${path}/decision`} email={email} {...decision} />}
      {can.reopen_review && (
        <ConfirmDialog
          trigger={
            <Button variant="secondary">
              <Trans comment="Button that takes back the decision made on an application, to review it again">
                Reopen review
              </Trans>
            </Button>
          }
          title={t`Reopen the review?`}
          fields={
            <TextField
              name="reason"
              label={t({ comment: 'Label of the field where a reviewer explains their decision', message: 'Reason' })}
              description={t`Why the decision is taken back. The applicant will read it.`}
              multiline
              isRequired
            />
          }
          confirmLabel={t({
            comment: 'Button that confirms the decision on an application should be taken back',
            message: 'Reopen review',
          })}
          confirmVariant="primary"
          action={`${path}/decision`}
          method="delete"
        >
          <Trans>The decision will be taken back, and the application will be under review again.</Trans>
        </ConfirmDialog>
      )}
    </>
  );
}
