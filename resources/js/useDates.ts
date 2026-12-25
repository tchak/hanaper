import { getLocalTimeZone } from '@internationalized/date';
import { useLingui } from '@lingui/react';
import { useSyncExternalStore } from 'react';

const never = () => () => {};

/** How to write a moment that matters to the minute, such as a deadline: with its time, and the time zone it is in. */
export const toTheMinute: Intl.DateTimeFormatOptions = {
  year: 'numeric',
  month: 'long',
  day: 'numeric',
  hour: '2-digit',
  minute: '2-digit',
  timeZoneName: 'short',
};

/**
 * The time zone of the user. The server that renders the page doesn't know it: it goes by UTC, and so does the browser
 * until it has taken over the page, which has to say what the server wrote.
 */
export function useTimeZone(): string {
  return useSyncExternalStore(never, getLocalTimeZone, () => 'UTC');
}

/** Writes moments as dates in the time zone of the user: see `useTimeZone`. */
export function useDates(options: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  const { i18n } = useLingui();
  const timeZone = useTimeZone();

  return new Intl.DateTimeFormat(i18n.locale, { ...options, timeZone });
}
