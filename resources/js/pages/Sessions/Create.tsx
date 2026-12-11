import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../../components/Button';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { PasskeySignIn } from '../../components/PasskeySignIn';
import { TextField } from '../../components/TextField';
import { GuestLayout } from '../../layouts/GuestLayout';

export default function Create() {
  const { t } = useLingui();

  return (
    <GuestLayout
      title={t({ context: 'page title', comment: 'Title of the sign-in page', message: 'Sign in' })}
      footer={
        <Trans>
          No account yet? <Link href="/signup">Sign up</Link>
        </Trans>
      }
    >
      <Form action="/signin" method="post" className="flex flex-col gap-4">
        {({ processing }) => (
          <>
            <TextField
              label={t({ comment: 'Label of the email address field on the sign-in form', message: 'Email' })}
              name="email"
              type="email"
              autoComplete="email webauthn"
              isRequired
              autoFocus
            />
            <TextField
              label={t({ comment: 'Label of the password field on the sign-in form', message: 'Password' })}
              name="password"
              type="password"
              autoComplete="current-password"
              isRequired
            />
            <p className="-mt-2 text-sm">
              <Link href="/forgot-password">
                <Trans comment="Link on the sign-in page to the page where users ask for a link to choose a new password">
                  Forgot your password?
                </Trans>
              </Link>
            </p>
            <Button type="submit" isPending={processing}>
              <Trans context="button" comment="Button that submits the sign-in form">
                Sign in
              </Trans>
            </Button>
          </>
        )}
      </Form>

      <PasskeySignIn />
    </GuestLayout>
  );
}
