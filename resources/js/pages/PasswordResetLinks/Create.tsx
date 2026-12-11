import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../../components/Button';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { TextField } from '../../components/TextField';
import { GuestLayout } from '../../layouts/GuestLayout';

export default function Create() {
  const { t } = useLingui();

  return (
    <GuestLayout
      title={t({
        context: 'page title',
        comment: 'Title of the page where users who forgot their password ask for a link to choose a new one',
        message: 'Forgot your password?',
      })}
      footer={
        <Trans comment="Shown under the form that asks for a password reset link">
          Remembered it? <Link href="/signin">Sign in</Link>
        </Trans>
      }
    >
      <p className="text-sm text-zinc-600 dark:text-zinc-400">
        <Trans>Enter the email address you sign in with, and we'll send you a link to choose a new password.</Trans>
      </p>

      <Form action="/forgot-password" method="post" resetOnSuccess className="flex flex-col gap-4">
        {({ processing }) => (
          <>
            <TextField
              label={t({
                comment: 'Label of the email address field on the form that asks for a password reset link',
                message: 'Email',
              })}
              name="email"
              type="email"
              autoComplete="email"
              isRequired
              autoFocus
            />
            <Button type="submit" isPending={processing}>
              <Trans comment="Button that emails the user a link to choose a new password">Send reset link</Trans>
            </Button>
          </>
        )}
      </Form>
    </GuestLayout>
  );
}
