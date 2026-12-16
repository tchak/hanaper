import { router } from '@inertiajs/react';
import { NotSupportedError, PasskeyExistsError, ServerError, UserCancelledError } from '@laravel/passkeys';
import { usePasskeyRegister } from '@laravel/passkeys/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { useState } from 'react';

import { Button } from './Button';
import { Card } from './Card';
import { Form } from './Form';
import { TextField } from './TextField';

const routes = { options: '/profile/passkeys/options', submit: '/profile/passkeys' };

/**
 * Adds a passkey in two steps: the form first confirms the user's password, which is what lets
 * their session add one, then the browser asks the device or password manager for the passkey.
 */
export function AddPasskeyForm() {
  const { t } = useLingui();
  const [name, setName] = useState('');
  const [password, setPassword] = useState('');
  const { register, isLoading, errorInstance, isSupported } = usePasskeyRegister({
    routes,
    onSuccess: () => {
      setName('');
      router.reload();
    },
  });

  if (!isSupported) {
    return (
      <p className="text-sm text-fg-muted">
        <Trans>This browser can't create passkeys.</Trans>
      </p>
    );
  }

  let error: string | undefined;

  if (errorInstance instanceof UserCancelledError) {
    error = t`The passkey wasn't added: the request was cancelled or timed out.`;
  } else if (errorInstance instanceof PasskeyExistsError) {
    error = t`This device or password manager already holds a passkey for your account.`;
  } else if (errorInstance instanceof NotSupportedError) {
    error = t`This browser can't create passkeys.`;
  } else if (errorInstance instanceof ServerError && errorInstance.status === 403) {
    error = t`Enter your password again to add a passkey.`;
  } else if (errorInstance instanceof ServerError && errorInstance.status === 409) {
    error = t`Your account has as many passkeys as it can hold. Remove one first.`;
  } else if (errorInstance) {
    error = t`The passkey couldn't be added. Try again.`;
  }

  return (
    <Card className="max-w-2xl">
      <Form
        action="/profile/password-confirmation"
        method="post"
        // The password is cleared whatever the answer. The name stays: it is needed once the password
        // is confirmed, and worth keeping when it isn't.
        onFinish={() => setPassword('')}
        options={{ preserveScroll: true }}
        onSuccess={() => register(name.trim())}
        className="flex flex-col gap-4"
      >
        {({ processing }) => (
          <>
            <TextField
              label={t({
                comment: 'Label of the field where users name a passkey they are adding, to tell it from their others',
                message: 'Passkey name',
              })}
              description={t`Something that tells you where it is kept, like "MacBook" or "Password manager".`}
              value={name}
              onChange={setName}
              maxLength={100}
              autoComplete="off"
              isRequired
            />
            <TextField
              label={t({
                comment: 'Label of the field for the password the user has now, on the form that adds a passkey',
                message: 'Current password',
              })}
              description={t`A passkey signs in to your account, so we check it is you adding it.`}
              name="current_password"
              value={password}
              onChange={setPassword}
              type="password"
              autoComplete="current-password"
              isRequired
            />
            {error && (
              <p role="alert" className="text-sm text-error">
                {error}
              </p>
            )}
            <Button
              type="submit"
              isPending={processing || isLoading}
              isDisabled={name.trim() === ''}
              className="self-start"
            >
              <Trans comment="Button that starts adding a passkey to the user's account">Add passkey</Trans>
            </Button>
          </>
        )}
      </Form>
    </Card>
  );
}
