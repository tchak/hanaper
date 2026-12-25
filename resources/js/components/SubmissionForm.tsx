import { Trans, useLingui } from '@lingui/react/macro';
import { useState } from 'react';

import { Button } from './Button';
import { Card } from './Card';
import { SaveLabel } from './DetailsForm';
import { Form } from './Form';
import { Link } from './Link';
import { Radio, RadioGroup } from './RadioGroup';

/** What becomes of an application once it is submitted: it waits for a reviewer, is put under review, or is approved. */
export type OnSubmission = 'wait' | 'start_review' | 'approve';

interface Props {
  /** The address of the repository. */
  path: string;
  onSubmission: OnSubmission;
  /** Whether the form can have the reviewers answer a field before an application is approved. */
  requiresReview: boolean;
}

/** The form that sets what becomes of the applications to a repository once they are submitted. */
export function SubmissionForm({ path, requiresReview, ...current }: Props) {
  const { t } = useLingui();
  const [onSubmission, setOnSubmission] = useState(current.onSubmission);

  return (
    <Card className="max-w-2xl">
      <Form
        action={`${path}/submission`}
        method="patch"
        transform={() => ({ on_submission: onSubmission })}
        className="flex flex-col gap-6"
      >
        {({ processing, errors }) => (
          <>
            <RadioGroup
              label={t({
                comment:
                  'Label of the choice of what happens to an application to a repository, as for a grant, once sent',
                message: 'Once an application is submitted',
              })}
              description={t`Applies once to each application submitted from now on. Those already submitted stay as they are.`}
              value={onSubmission}
              onChange={(value) => setOnSubmission(value as OnSubmission)}
              isInvalid={Boolean(errors.on_submission)}
              errorMessage={errors.on_submission}
            >
              <Radio value="wait">
                <Trans comment="Under 'Once an application is submitted'; 'it' is the application">
                  It waits for a reviewer, and can be corrected until its review starts
                </Trans>
              </Radio>
              <Radio value="start_review">
                <Trans comment="Under 'Once an application is submitted'; 'it' is the application">
                  It goes under review at once, and can't be corrected
                </Trans>
              </Radio>
              <Radio value="approve">
                <Trans comment="Under 'Once an application is submitted'; 'it' is the application">
                  It is approved at once, without a review
                </Trans>
              </Radio>
            </RadioGroup>
            {onSubmission === 'approve' && requiresReview && (
              <p
                role="note"
                className="rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg"
              >
                <Trans>
                  The form has fields for reviewers only that have to be answered before a decision. An application that
                  still needs one answered once it is submitted stays under review until its reviewers decide on it.
                </Trans>
              </p>
            )}
            <div className="flex items-center gap-3">
              <Button type="submit" isPending={processing}>
                <SaveLabel />
              </Button>
              <Link href={path} variant="secondary">
                <Trans comment="Link that leaves a form without saving">Cancel</Trans>
              </Link>
            </div>
          </>
        )}
      </Form>
    </Card>
  );
}
