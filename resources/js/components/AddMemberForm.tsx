import { Trans, useLingui } from '@lingui/react/macro';
import type { ReactNode } from 'react';

import { Button } from './Button';
import { Card } from './Card';
import { EmailField } from './EmailField';
import { Form } from './Form';
import { Section } from './Section';

interface Props {
  /** The URL the person is invited at: the memberships of an organization or team, the ownerships of an application. */
  action: string;
  /** What the form is called, and its button: an application has owners, not members. */
  title?: ReactNode;
  submitLabel?: ReactNode;
  /** What becomes of the person, said under the field. */
  description?: string;
}

export function AddMemberForm({ action, title, submitLabel, description }: Props) {
  const { t } = useLingui();

  return (
    <Section
      title={
        title ?? (
          <Trans context="heading" comment="Heading above the form that adds a member to an organisation or a team">
            Add member
          </Trans>
        )
      }
    >
      <Card className="max-w-2xl">
        <Form
          action={action}
          method="post"
          resetOnSuccess
          options={{ preserveScroll: true }}
          className="flex flex-col gap-4"
        >
          {({ processing }) => (
            <>
              <EmailField
                label={t({
                  comment: 'Label of the field for the email address of the person to add',
                  message: 'Email',
                })}
                description={description ?? t`They get an invitation by email, and join once they accept it.`}
              />
              <Button type="submit" isPending={processing} className="self-start">
                {submitLabel ?? (
                  <Trans
                    context="button"
                    comment="Button that submits the form adding a member to an organisation or a team"
                  >
                    Add member
                  </Trans>
                )}
              </Button>
            </>
          )}
        </Form>
      </Card>
    </Section>
  );
}
