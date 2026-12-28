import { Trans, useLingui } from '@lingui/react/macro';
import { useState } from 'react';

import { Button } from '../Button';
import { Card } from '../Card';
import { Checkbox, CheckboxGroup } from '../CheckboxGroup';
import { Form } from '../Form';
import { Link } from '../Link';
import { Radio, RadioGroup } from '../RadioGroup';

interface Props {
  /** The address of the application that is duplicated. */
  path: string;
  /** Its other owners, who can be kept. */
  owners: { id: string; email: string }[];
  /** Whether the form was changed since the one the application answers. */
  hasOtherForm: boolean;
}

/** The form that starts an application from another, and says what it has of it. */
export function DuplicateApplicationForm({ path, owners, hasOtherForm }: Props) {
  const { t } = useLingui();
  const [answers, setAnswers] = useState('copied');
  const [kept, setKept] = useState(owners.map((owner) => owner.id));

  return (
    <Card className="max-w-2xl">
      <Form
        action={`${path}/duplicate`}
        method="post"
        transform={() => ({
          copies_answers: answers === 'copied',
          // One who left since the page was first shown is no longer there to be unticked.
          owners: owners.map((owner) => owner.id).filter((id) => kept.includes(id)),
        })}
        className="flex flex-col gap-6"
      >
        {({ processing, errors }) => (
          <>
            <RadioGroup
              label={t({
                comment:
                  'Label of the choice, on the form that duplicates an application, of what the new one starts with',
                message: 'Answers',
              })}
              description={
                answers === 'copied' && hasOtherForm
                  ? t`The form has changed since this application. The answers it no longer asks for aren't copied, and it may ask for others.`
                  : undefined
              }
              value={answers}
              onChange={setAnswers}
              isInvalid={Boolean(errors.copies_answers)}
              errorMessage={errors.copies_answers}
            >
              <Radio value="copied">
                <Trans comment="Under 'Answers', on the form that duplicates an application">Copy the answers</Trans>
              </Radio>
              <Radio value="empty">
                <Trans comment="Under 'Answers', on the form that duplicates an application">
                  Start with an empty form
                </Trans>
              </Radio>
            </RadioGroup>
            {owners.length > 0 && (
              <CheckboxGroup
                label={t({
                  comment:
                    'Label of the list of the other owners of an application, on the form that duplicates it: those ticked are to own the new one too',
                  message: 'Owners to keep',
                })}
                description={t`They get an invitation by email, and own the new application with you once they accept it.`}
                value={kept}
                onChange={setKept}
                isInvalid={Boolean(errors.owners)}
                errorMessage={errors.owners}
              >
                {owners.map((owner) => (
                  <Checkbox key={owner.id} value={owner.id}>
                    {owner.email}
                  </Checkbox>
                ))}
              </CheckboxGroup>
            )}
            <div className="flex items-center gap-3">
              <Button type="submit" isPending={processing}>
                <Trans context="button" comment="Button that submits the form that duplicates an application; a verb">
                  Duplicate
                </Trans>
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
