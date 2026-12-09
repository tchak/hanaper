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
      title={t`Create your account`}
      footer={
        <Trans>
          Already have an account? <Link href="/signin">Sign in</Link>
        </Trans>
      }
    >
      <Form action="/signup" method="post" className="flex flex-col gap-4">
        {({ processing }) => (
          <>
            <TextField
              label={t({ comment: 'Label of the email address field on the sign-up form', message: 'Email' })}
              name="email"
              type="email"
              autoComplete="email"
              isRequired
              autoFocus
            />
            <TextField
              label={t({ comment: 'Label of the password field on the sign-up form', message: 'Password' })}
              name="password"
              type="password"
              autoComplete="new-password"
              description={t`At least 8 characters.`}
              isRequired
            />
            <Button type="submit" isPending={processing}>
              <Trans comment="Button that submits the sign-up form and creates the account">Sign up</Trans>
            </Button>
          </>
        )}
      </Form>
    </GuestLayout>
  );
}
