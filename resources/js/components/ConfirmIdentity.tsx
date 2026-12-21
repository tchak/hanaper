import { useHttp } from '@inertiajs/react';
import { ServerError, UserCancelledError } from '@laravel/passkeys';
import { usePasskeyVerify } from '@laravel/passkeys/react';
import { Trans, useLingui } from '@lingui/react/macro';
import { type ReactNode, useState } from 'react';
import { Form as AriaForm, Dialog, Heading, Modal, ModalOverlay } from 'react-aria-components';

import { Button } from './Button';
import { TextField } from './TextField';

/** Whether the session's user confirmed it is them a moment ago, and whether they can with a passkey. */
interface Status {
  confirmed: boolean;
  has_passkeys: boolean;
}

interface Asking {
  hasPasskeys: boolean;
  resolve: (confirmed: boolean) => void;
}

/**
 * What an action that only the user may take, such as creating a token, goes through first: it asks the user to
 * confirm it is them, with a passkey if they have one, or their password, unless they did a moment ago. Render
 * `dialog` somewhere in the component that uses it.
 */
export function useIdentityConfirmation(): { ensureConfirmed: () => Promise<boolean>; dialog: ReactNode } {
  const [asking, setAsking] = useState<Asking | null>(null);
  const status = useHttp<Record<string, never>, Status>();

  /** Resolves `true` once the user has confirmed it is them, and `false` if they gave up. */
  async function ensureConfirmed() {
    const { confirmed, has_passkeys } = await status.get('/profile/confirmation');

    if (confirmed) return true;

    return new Promise<boolean>((resolve) => setAsking({ hasPasskeys: has_passkeys, resolve }));
  }

  function finish(confirmed: boolean) {
    asking?.resolve(confirmed);
    setAsking(null);
  }

  const dialog = asking && (
    <ConfirmIdentityDialog
      hasPasskeys={asking.hasPasskeys}
      onConfirmed={() => finish(true)}
      onCancel={() => finish(false)}
    />
  );

  return { ensureConfirmed, dialog };
}

interface DialogProps {
  hasPasskeys: boolean;
  onConfirmed: () => void;
  onCancel: () => void;
}

function ConfirmIdentityDialog({ hasPasskeys, onConfirmed, onCancel }: DialogProps) {
  const [withPassword, setWithPassword] = useState(!hasPasskeys);

  return (
    <ModalOverlay
      isOpen
      isDismissable
      onOpenChange={(isOpen) => !isOpen && onCancel()}
      className="fixed inset-0 z-20 flex items-center justify-center bg-black/40 p-4"
    >
      <Modal className="max-h-full w-full max-w-md overflow-y-auto rounded-box border border-line bg-surface p-6 text-fg shadow-xl">
        <Dialog className="flex flex-col gap-4 outline-none">
          <Heading slot="title" className="text-lg font-heading">
            <Trans comment="Title of the dialog that asks users to prove it is them before a sensitive action">
              Confirm it's you
            </Trans>
          </Heading>
          {withPassword ? (
            <PasswordConfirmation onConfirmed={onConfirmed} onCancel={onCancel} />
          ) : (
            <PasskeyConfirmation
              onConfirmed={onConfirmed}
              onCancel={onCancel}
              onUsePassword={() => setWithPassword(true)}
            />
          )}
        </Dialog>
      </Modal>
    </ModalOverlay>
  );
}

const passkeyRoutes = { options: '/profile/confirmation/passkey/options', submit: '/profile/confirmation/passkey' };

function PasskeyConfirmation({
  onConfirmed,
  onCancel,
  onUsePassword,
}: Omit<DialogProps, 'hasPasskeys'> & { onUsePassword: () => void }) {
  const { t } = useLingui();
  const { verify, isLoading, errorInstance, isSupported } = usePasskeyVerify({
    routes: passkeyRoutes,
    onSuccess: onConfirmed,
  });

  // A browser that can't use passkeys can still take the password.
  if (!isSupported) return <PasswordConfirmation onConfirmed={onConfirmed} onCancel={onCancel} />;

  let error: string | undefined;

  if (errorInstance instanceof ServerError && errorInstance.status === 422) {
    error = t`This passkey isn't one of yours. Try another, or use your password.`;
  } else if (errorInstance instanceof ServerError && errorInstance.status === 429) {
    error = t`Too many attempts. Wait a minute and try again.`;
  } else if (errorInstance && !(errorInstance instanceof UserCancelledError)) {
    error = t`Confirming with a passkey didn't work. Try again, or use your password.`;
  }

  return (
    <>
      <p className="text-sm text-fg-muted">
        <Trans>Use one of your passkeys to continue.</Trans>
      </p>
      {error && (
        <p role="alert" className="text-sm text-error">
          {error}
        </p>
      )}
      <div className="flex flex-col gap-3">
        <Button onPress={() => void verify()} isPending={isLoading} autoFocus>
          <Trans comment="Button that confirms it is the user with one of their passkeys">Use your passkey</Trans>
        </Button>
        <Button variant="secondary" onPress={onUsePassword}>
          <Trans comment="Button that confirms it is the user with their password rather than a passkey">
            Use your password instead
          </Trans>
        </Button>
        <Button variant="secondary" onPress={onCancel}>
          <Trans comment="Button that closes the dialog asking users to confirm it is them, without doing anything">
            Cancel
          </Trans>
        </Button>
      </div>
    </>
  );
}

function PasswordConfirmation({ onConfirmed, onCancel }: Omit<DialogProps, 'hasPasskeys'>) {
  const { t } = useLingui();
  const [password, setPassword] = useState('');
  const [hasFailed, setFailed] = useState(false);
  const http = useHttp<Record<string, never>, Record<string, never>>();
  const errors = http.errors as Record<string, string>;

  async function submit() {
    setFailed(false);
    http.transform(() => ({ current_password: password }));

    // A wrong password is told under its field, anything else here.
    const failed = () => setFailed(true);

    try {
      await http.post('/profile/confirmation', {
        onSuccess: onConfirmed,
        onHttpException: failed,
        onNetworkError: failed,
      });
    } catch {
      // Told above.
    } finally {
      setPassword('');
    }
  }

  return (
    <AriaForm
      validationErrors={errors}
      validationBehavior="aria"
      onSubmit={(event) => {
        event.preventDefault();
        if (!http.processing) void submit();
      }}
      className="flex flex-col gap-4"
    >
      <p className="text-sm text-fg-muted">
        <Trans>Enter your password to continue.</Trans>
      </p>
      <TextField
        name="current_password"
        label={t({
          comment:
            'Label of the field for the password the user has now, in the dialog that asks them to confirm it is them',
          message: 'Current password',
        })}
        value={password}
        onChange={setPassword}
        type="password"
        autoComplete="current-password"
        autoFocus
        isRequired
      />
      {hasFailed && (
        <p role="alert" className="text-sm text-error">
          <Trans>Your password couldn't be checked. Try again.</Trans>
        </p>
      )}
      <div className="flex justify-end gap-3">
        <Button variant="secondary" onPress={onCancel}>
          <Trans comment="Button that closes the dialog asking users to confirm it is them, without doing anything">
            Cancel
          </Trans>
        </Button>
        <Button type="submit" isPending={http.processing}>
          <Trans comment="Button that confirms it is the user with the password they typed">Confirm</Trans>
        </Button>
      </div>
    </AriaForm>
  );
}
