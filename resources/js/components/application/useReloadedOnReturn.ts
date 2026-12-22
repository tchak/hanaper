import { router } from '@inertiajs/react';
import { useEffect } from 'react';

import { isShown } from './send';

/**
 * Loads the page at the path again each time the user comes back to it, while it waits for something they do elsewhere,
 * as in another tab: sign in again, or confirm their email address. It stays as it is for as long as nobody who can see
 * it is signed in.
 */
export function useReloadedOnReturn(path: string, isWaiting: boolean) {
  useEffect(() => {
    if (!isWaiting) return;

    let isLeft = false;
    let isAsking = false;
    const comeBack = async () => {
      // Coming back to a tab may tell of both.
      if (isAsking || document.visibilityState === 'hidden') return;

      isAsking = true;
      const isSignedIn = await isShown(path);
      isAsking = false;
      if (isSignedIn && !isLeft) router.reload();
    };

    window.addEventListener('focus', comeBack);
    document.addEventListener('visibilitychange', comeBack);

    return () => {
      isLeft = true;
      window.removeEventListener('focus', comeBack);
      document.removeEventListener('visibilitychange', comeBack);
    };
  }, [path, isWaiting]);
}
