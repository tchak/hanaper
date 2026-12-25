import { parseAbsolute, parseDateTime, toCalendarDateTime } from '@internationalized/date';

/** A moment as a date picker takes it: the time clocks show then in the time zone, as `2026-12-31T23:59:00`. */
export function asPicked(moment: string, timeZone: string): string {
  return toCalendarDateTime(parseAbsolute(moment, timeZone)).toString();
}

/** The moment clocks of the time zone show the time that was picked, as the server takes it. */
export function asMoment(picked: string, timeZone: string): string {
  return parseDateTime(picked).toDate(timeZone).toISOString();
}
