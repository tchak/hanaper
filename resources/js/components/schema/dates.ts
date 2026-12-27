import { parseDate, parseDateTime } from '@internationalized/date';
import type { I18n } from '@lingui/core';

/**
 * A date as it is read, with its time when it has one. It comes written out in no time zone, as `2024-05-10` or
 * `2024-05-10T14:30`, and is shown as written, whatever the time zone of who reads it.
 */
export function dateAsWritten(i18n: I18n, written: string): string {
  return written.includes('T')
    ? i18n.date(parseDateTime(written).toDate('UTC'), { dateStyle: 'medium', timeStyle: 'short', timeZone: 'UTC' })
    : i18n.date(parseDate(written).toDate('UTC'), { dateStyle: 'medium', timeZone: 'UTC' });
}

/**
 * The same, or nothing for what isn't a date. A rule that sends applications to a team keeps the value it had when
 * its field becomes one of another type.
 */
export function dateIfWritten(i18n: I18n, written: string): string | null {
  return isWrittenDate(written, written.includes('T')) ? dateAsWritten(i18n, written) : null;
}

/** Whether a text is a date written out, as its field takes it: with a time only when the field has one. */
export function isWrittenDate(written: string, withTime: boolean): boolean {
  try {
    (withTime ? parseDateTime : parseDate)(written);

    return true;
  } catch {
    return false;
  }
}
