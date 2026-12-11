import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../../components/Button';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { TextField } from '../../components/TextField';
import { GuestLayout } from '../../layouts/GuestLayout';

interface Props {
  /** What the reset link carries, and the form sends back to prove it comes from that link. */
  token: string;
  /** The address the link was sent to, which is the one the account signs in with. */
  email: string;
}

export default function Create({ token, email }: Props) {
  const { t } = useLingui();

  return (
    <GuestLayout
      title={t({
        context: 'page title',
        comment: 'Title of the page a password reset link leads to, where the user types their new password',
        message: 'Choose a new password',
      })}
      footer={
        <Trans comment="Shown under the form where a user who followed a reset link types their new password">
          Remembered it? <Link href="/signin">Sign in</Link>
        </Trans>
      }
    >
      <Form action="/reset-password" method="post" className="flex flex-col gap-4">
        {({ processing }) => (
          <>
            <input type="hidden" name="token" value={token} />
            <TextField
              label={t({
                comment:
                  'Label of the read-only field showing which account a new password is being chosen for, by its email address',
                message: 'Email',
              })}
              name="email"
              type="email"
              defaultValue={email}
              // Read-only and marked as the username, so a password manager saves the new password
              // for the right account.
              autoComplete="username"
              isReadOnly
              isRequired
            />
            <TextField
              label={t({
                comment: 'Label of the field for the password that replaces the one the user forgot',
                message: 'New password',
              })}
              name="password"
              type="password"
              autoComplete="new-password"
              description={t`At least 8 characters. You'll be signed in here, and signed out everywhere else.`}
              isRequired
              autoFocus
            />
            <Button type="submit" isPending={processing}>
              <Trans comment="Button that saves the new password of a user who followed a reset link">
                Reset password
              </Trans>
            </Button>
          </>
        )}
      </Form>
    </GuestLayout>
  );
}
