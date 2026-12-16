import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../Button';
import { Card } from '../Card';
import { Form } from '../Form';
import { Section } from '../Section';
import { TextField } from '../TextField';

export function ChangePassword() {
  const { t } = useLingui();

  return (
    <Section
      title={
        <Trans context="heading" comment="Heading above the form where users change their password">
          Change password
        </Trans>
      }
    >
      <Card className="max-w-2xl">
        <Form
          action="/profile/password"
          method="put"
          resetOnSuccess
          resetOnError
          options={{ preserveScroll: true }}
          className="flex flex-col gap-4"
        >
          {({ processing }) => (
            <>
              <TextField
                label={t({
                  comment: 'Label of the field for the password the user has now, on the form that changes it',
                  message: 'Current password',
                })}
                name="current_password"
                type="password"
                autoComplete="current-password"
                isRequired
              />
              <TextField
                label={t({
                  comment: 'Label of the field for the password the user wants from now on',
                  message: 'New password',
                })}
                name="password"
                type="password"
                autoComplete="new-password"
                description={t`At least 8 characters. Changing your password signs you out of your other sessions, and we confirm the change by email.`}
                isRequired
              />
              <Button type="submit" isPending={processing} className="self-start">
                <Trans context="button" comment="Button that saves the user's new password">
                  Change password
                </Trans>
              </Button>
            </>
          )}
        </Form>
      </Card>
    </Section>
  );
}
