import { useLingui } from '@lingui/react';
import { useSyncExternalStore } from 'react';

const never = () => () => {};

/**
 * Writes moments as dates in the time zone of the user. The server that renders the page doesn't know it: it writes them
 * in UTC, and so does the browser until it has taken over the page, which has to say what the server wrote.
 */
export function useDates(options: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  const { i18n } = useLingui();
  const timeZone = useSyncExternalStore(
    never,
    () => undefined,
    () => 'UTC',
  );

  return new Intl.DateTimeFormat(i18n.locale, { ...options, timeZone });
}
