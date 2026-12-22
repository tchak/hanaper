import { usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../../components/Button';
import { Card } from '../../components/Card';
import { Form } from '../../components/Form';
import { AppLayout } from '../../layouts/AppLayout';
import type { SharedProps } from '../../types';

export default function Create() {
  const { t } = useLingui();
  const { auth } = usePage<SharedProps>().props;
  const email = auth.user?.email;
  const title = t`Confirm your email address`;

  return (
    <AppLayout title={title}>
      <h1 className="text-2xl font-heading">{title}</h1>

      <Card className="flex flex-col gap-4">
        <p className="text-sm">
          <Trans comment="{email} is the address the user signed up with">
            We've sent a confirmation link to <strong>{email}</strong>. Open it to start using your account.
          </Trans>
        </p>
        <p className="text-sm text-fg-muted">
          <Trans>The link is valid for one hour. If it hasn't arrived or has expired, ask for a new one.</Trans>
        </p>
        <p className="text-sm text-fg-muted">
          <Trans>
            An account whose address isn't confirmed within a week is deleted, as are its applications once nobody has
            changed them for a week.
          </Trans>
        </p>

        <Form action="/verify-email" method="post" className="self-start">
          {({ processing }) => (
            <Button type="submit" isPending={processing}>
              <Trans comment="Button that emails the user a new link to confirm their address">Send a new link</Trans>
            </Button>
          )}
        </Form>
      </Card>
    </AppLayout>
  );
}
