import { usePage } from '@inertiajs/react';
import { Trans } from '@lingui/react/macro';

import type { SharedProps } from '../../types';
import { Button } from '../Button';
import { Form } from '../Form';
import { useReloadedOnReturn } from './useReloadedOnReturn';

/**
 * Asks the user to confirm their email address, in place of what submits their draft. The link opens in another tab:
 * the draft can be submitted once they come back from it.
 */
export function ConfirmAddress({ path }: { /** The address of the application. */ path: string }) {
  const { auth } = usePage<SharedProps>().props;
  const email = auth.user?.email;

  useReloadedOnReturn(path, true);

  return (
    <div className="flex flex-col gap-3 rounded-box border border-warning-line bg-warning-soft px-4 py-3 text-sm text-warning-soft-fg">
      <p>
        <Trans comment="On the last step of an application form, in place of the button that submits it; {email} is the address the user signed up with">
          Confirm your email address to submit this application. Open the link we sent to <strong>{email}</strong>, then
          come back here. A link is valid for one hour.
        </Trans>
      </p>
      <Form action="/verify-email" method="post" className="self-start">
        {({ processing }) => (
          <Button type="submit" variant="secondary" isPending={processing}>
            <Trans>Send a new link</Trans>
          </Button>
        )}
      </Form>
    </div>
  );
}
