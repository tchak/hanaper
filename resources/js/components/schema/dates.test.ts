import { setupI18n } from '@lingui/core';
import { afterEach, expect, test, vi } from 'vite-plus/test';

import { dateAsWritten } from './dates';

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
