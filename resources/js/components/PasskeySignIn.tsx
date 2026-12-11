import { router } from '@inertiajs/react';
import { ServerError, UserCancelledError } from '@laravel/passkeys';
import { usePasskeyVerify } from '@laravel/passkeys/react';
import { Trans, useLingui } from '@lingui/react/macro';

import { Button } from './Button';

const routes = { options: '/signin/passkey/options', submit: '/signin/passkey' };

/**
 * Signs in with a passkey, from the button or from the passkeys the browser suggests in the
 * field marked `autocomplete="… webauthn"` on the same page. Renders nothing where passkeys aren't
 * supported.
 */
export function PasskeySignIn() {
  const { t } = useLingui();
  const { verify, isLoading, errorInstance, isSupported } = usePasskeyVerify({
    autofill: true,
    routes,
    onSuccess: ({ redirect }) => router.visit(redirect ?? '/'),
  });

  if (!isSupported) {
    return null;
  }

  let error: string | undefined;

  if (errorInstance instanceof ServerError && errorInstance.status === 422) {
    error = t`We don't know this passkey. It may have been removed from your account.`;
  } else if (errorInstance instanceof ServerError && errorInstance.status === 429) {
    error = t`Too many attempts. Wait a minute and try again.`;
  } else if (errorInstance && !(errorInstance instanceof UserCancelledError)) {
    error = t`Signing in with a passkey didn't work. Try again, or use your password.`;
  }

  return (
    <div className="flex flex-col gap-4">
      <p className="flex items-center gap-3 text-xs text-zinc-500 uppercase before:h-px before:flex-1 before:bg-zinc-200 after:h-px after:flex-1 after:bg-zinc-200 dark:text-zinc-400 dark:before:bg-zinc-800 dark:after:bg-zinc-800">
        <Trans comment="Separator between the password sign-in form and the button to sign in with a passkey instead">
          or
        </Trans>
      </p>
      <Button variant="secondary" onPress={verify} isPending={isLoading}>
        <Trans comment="Button on the sign-in page; signs in with a passkey instead of an email address and password">
          Sign in with a passkey
        </Trans>
      </Button>
      {error && (
        <p role="alert" className="text-sm text-red-600 dark:text-red-400">
          {error}
        </p>
      )}
    </div>
  );
}
