import { router } from '@inertiajs/react';
import { NotSupportedError, PasskeyExistsError, ServerError, UserCancelledError } from '@laravel/passkeys';
import { usePasskeyRegister } from '@laravel/passkeys/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { useState } from 'react';
import { Form } from 'react-aria-components';

import { Button } from './Button';
import { Card } from './Card';
import { useIdentityConfirmation } from './ConfirmIdentity';
import { TextField } from './TextField';

const routes = { options: '/profile/passkeys/options', submit: '/profile/passkeys' };

/**
 * Adds a passkey in two steps: the user first confirms it is them, which is what lets their session add one, then the
 * browser asks the device or password manager for the passkey.
 */
export function AddPasskeyForm() {
  const { t } = useLingui();
  const [name, setName] = useState('');
  const [isConfirming, setConfirming] = useState(false);
  const [hasFailed, setFailed] = useState(false);
  const { ensureConfirmed, dialog } = useIdentityConfirmation();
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
    error = t`Confirm it's you again to add a passkey.`;
  } else if (errorInstance instanceof ServerError && errorInstance.status === 409) {
    error = t`Your account has as many passkeys as it can hold. Remove one first.`;
  } else if (errorInstance || hasFailed) {
    error = t`The passkey couldn't be added. Try again.`;
  }

  async function add() {
    setFailed(false);
    setConfirming(true);

    try {
      if (await ensureConfirmed()) await register(name.trim());
    } catch {
      setFailed(true);
    } finally {
      setConfirming(false);
    }
  }

  return (
    <Card className="max-w-2xl">
      <Form
        onSubmit={(event) => {
          event.preventDefault();
          if (!isConfirming && !isLoading) void add();
        }}
        className="flex flex-col gap-4"
      >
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
        {error && (
          <p role="alert" className="text-sm text-error">
            {error}
          </p>
        )}
        <Button
          type="submit"
          isPending={isConfirming || isLoading}
          isDisabled={name.trim() === ''}
          className="self-start"
        >
          <Trans comment="Button that starts adding a passkey to the user's account">Add passkey</Trans>
        </Button>
      </Form>
      {dialog}
    </Card>
  );
}
