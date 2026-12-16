import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from './Button';
import { Card } from './Card';
import { Form } from './Form';
import { Section } from './Section';
import { TextField } from './TextField';

interface Props {
  /** The memberships URL of the organization or team the person joins. */
  action: string;
}

export function AddMemberForm({ action }: Props) {
  const { t } = useLingui();

  return (
    <Section
      title={
        <Trans context="heading" comment="Heading above the form that adds a member to an organisation or a team">
          Add member
        </Trans>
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
              <TextField
                label={t({
                  comment: 'Label of the field for the email address of the person to add',
                  message: 'Email',
                })}
                description={t`People with a confirmed account join straight away. Anyone else gets an invitation by email.`}
                name="email"
                type="email"
                isRequired
              />
              <Button type="submit" isPending={processing} className="self-start">
                <Trans
                  context="button"
                  comment="Button that submits the form adding a member to an organisation or a team"
                >
                  Add member
                </Trans>
              </Button>
            </>
          )}
        </Form>
      </Card>
    </Section>
  );
}
