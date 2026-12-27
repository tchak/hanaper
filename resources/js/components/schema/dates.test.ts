import { setupI18n } from '@lingui/core';
import { afterEach, expect, test, vi } from 'vite-plus/test';

import { dateAsWritten, dateIfWritten, isWrittenDate } from './dates';

const i18n = setupI18n({ locale: 'en-GB', messages: { 'en-GB': {} } });

afterEach(() => {
  vi.unstubAllEnvs();
});

test.each(['Pacific/Kiritimati', 'Pacific/Pago_Pago'])('shows a date as it is written, read from %s', (timeZone) => {
  vi.stubEnv('TZ', timeZone);

  expect(dateAsWritten(i18n, '2024-05-10')).toBe('10 May 2024');
  expect(dateAsWritten(i18n, '2024-05-10T14:30')).toBe('10 May 2024, 14:30');
  expect(dateAsWritten(i18n, '2024-05-10T14:30:00')).toBe('10 May 2024, 14:30');
});

test('reads nothing of what a field kept from before it took dates', () => {
  expect(dateIfWritten(i18n, '2024-05-10')).toBe('10 May 2024');
  expect(dateIfWritten(i18n, '2024-05-10T14:30')).toBe('10 May 2024, 14:30');
  expect(dateIfWritten(i18n, 'paris')).toBeNull();
  expect(dateIfWritten(i18n, '2024-13-40')).toBeNull();
});

test('tells a date from one that has a time, which only the field of a date and a time takes', () => {
  expect(isWrittenDate('2024-05-10', false)).toBe(true);
  expect(isWrittenDate('2024-05-10T14:30', false)).toBe(false);
  expect(isWrittenDate('2024-05-10T14:30', true)).toBe(true);
  expect(isWrittenDate('paris', false)).toBe(false);
  expect(isWrittenDate('paris', true)).toBe(false);
});
