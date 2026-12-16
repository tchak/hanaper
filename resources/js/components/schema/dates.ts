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
