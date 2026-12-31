import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../../components/Button';
import { Form } from '../../components/Form';
import { Link } from '../../components/Link';
import { TextField } from '../../components/TextField';
import { GuestLayout } from '../../layouts/GuestLayout';

export default function TwoFactor() {
  const { t } = useLingui();

  return (
    <GuestLayout
      footer={
        <Link href="/signin">
          <Trans comment="Link on the page that asks for an authentication code, back to the sign-in form">
            Sign in with another account
          </Trans>
        </Link>
      }
    >
      <Form action="/signin/two-factor" method="post" resetOnError className="flex flex-col gap-4">
        {({ processing }) => (
          <>
            <TextField
              label={t({
                comment: 'Label of the field for the 6-digit code shown by an authenticator app',
                message: 'Authentication code',
              })}
              name="code"
              autoComplete="one-time-code"
              description={t`The 6-digit code your authenticator app shows, or one of your recovery codes.`}
              isRequired
              autoFocus
            />
            <Button type="submit" isPending={processing}>
              <Trans context="button" comment="Button that submits the sign-in form">
                Sign in
              </Trans>
            </Button>
          </>
        )}
      </Form>
    </GuestLayout>
  );
}
