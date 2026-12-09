import { usePage } from '@inertiajs/react';
import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from '../../components/Button';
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
      <h1 className="text-2xl font-semibold">{title}</h1>

      <div className="flex flex-col gap-4 rounded-lg border border-zinc-200 bg-white p-6 dark:border-zinc-800 dark:bg-zinc-900">
        <p className="text-sm">
          <Trans comment="{email} is the address the user signed up with">
            We've sent a confirmation link to <strong>{email}</strong>. Open it to start using your account.
          </Trans>
        </p>
        <p className="text-sm text-zinc-600 dark:text-zinc-400">
          <Trans>The link is valid for one hour. If it hasn't arrived or has expired, ask for a new one.</Trans>
        </p>

        <Form action="/verify-email" method="post" className="self-start">
          {({ processing }) => (
            <Button type="submit" isPending={processing}>
              <Trans comment="Button that emails the user a new link to confirm their address">Send a new link</Trans>
            </Button>
          )}
        </Form>
      </div>
    </AppLayout>
  );
}
