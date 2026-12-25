import { Trans, useLingui } from '@lingui/react/macro';
import { useId } from 'react';

import { Button } from '../Button';
import type { SentCorrection } from './changes';
import { CorrectionStep } from './CorrectionStep';
import { FormContext } from './FormContext';
import { FormNodes } from './FormNodes';
import { type FinalStep, FormPages } from './FormPages';
import { lacksOf, REVIEW } from './pages';
import { isSubmittable, ReviewStep, type Submission } from './ReviewStep';
import { SaveStatus } from './SaveStatus';
import { type FormOptions, useApplicationForm } from './useApplicationForm';
import { placed } from './visibility';

interface Props extends Omit<FormOptions, 'audience'> {
  /** The address the form is submitted to, or the correction sent to. */
  action: string;
  /** For a draft, whether it can be submitted. */
  submission?: Submission;
  /** For a correction, what it is made to: the form is then sent as one, rather than submitted. */
  correction?: SentCorrection;
  /** For the correction of a reviewer, where it is told what it does to the fields for the reviewers only. */
  outcomeUrl?: string;
}

/**
 * The form of an application, a page at a time, whose answers are saved as they are given, then a step to review it
 * and submit it from. Once the application is submitted, it is the form of a correction, which tells what it changes.
 */
export function ApplicationForm({ action, submission, outcomeUrl, ...options }: Props) {
  const { t } = useLingui();
  const { form, saving, pages, refused, now, changes, inConflict, errors, reasons, isRefused, submitTo, isSubmitting } =
    useApplicationForm(options);
  const { answers, hidden, correction } = form;
  const lacking = pages
    .map((page) => ({ page, lacks: lacksOf(page, answers, hidden, saving.refused, now) }))
    .filter(({ lacks }) => lacks.length > 0);
  const review = useId();
  const submit = () => submitTo(action);

  function finalStep(): FinalStep | undefined {
    if (correction) {
      return {
        id: REVIEW,
        label: t({
          comment:
            'Title of the last step of the corrections to an application, after its pages, from which they are sent',
          message: 'Review and send',
        }),
        content: (
          <CorrectionStep
            form={review}
            changes={changes}
            inConflict={inConflict}
            lacking={lacking}
            errors={reasons}
            refused={placed(pages)
              .filter(({ node }) => node.type === 'repetition' && node.id in errors)
              .map(({ node }) => ({ repetition: node, error: errors[node.id] }))}
            outcomeUrl={outcomeUrl && saving.state === 'saved' ? outcomeUrl : null}
            onSubmit={submit}
          />
        ),
        action: (
          <Button
            type="submit"
            form={review}
            isDisabled={lacking.length > 0 || refused.length > 0 || inConflict.length > 0 || changes.length === 0}
            isPending={isSubmitting}
          >
            <Trans comment="Button at the end of the corrections to an application, which gives them to the reviewers">
              Send corrections
            </Trans>
          </Button>
        ),
      };
    }

    return (
      submission && {
        id: REVIEW,
        label: t({
          comment: 'Title of the last step of an application form, after its pages, from which it is sent',
          message: 'Review and submit',
        }),
        content: (
          <ReviewStep
            path={options.path}
            form={review}
            nodes={pages}
            shown={form}
            lacking={lacking}
            errors={reasons}
            submission={submission}
            onSubmit={submit}
          />
        ),
        action: isSubmittable(submission) && (
          <Button
            type="submit"
            form={review}
            isDisabled={lacking.length > 0 || refused.length > 0}
            isPending={isSubmitting}
          >
            <Trans comment="Button at the end of an application form that sends it, as for a job or a grant">
              Submit
            </Trans>
          </Button>
        ),
      }
    );
  }

  return (
    <FormContext.Provider value={form}>
      <SaveStatus snapshot={saving} hasRefused={refused.length > 0} />
      <FormPages
        pages={pages}
        completed={pages.filter((page) => !lacking.some((lack) => lack.page === page)).map((page) => page.id)}
        invalid={pages.filter((page) => inConflict.includes(page) || isRefused(page)).map((page) => page.id)}
        final={finalStep()}
      >
        {(page) => <FormNodes nodes={page.children} row={null} depth={0} />}
      </FormPages>
    </FormContext.Provider>
  );
}
