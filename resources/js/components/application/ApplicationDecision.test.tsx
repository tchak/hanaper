import { I18nProvider } from '@lingui/react';
import { act } from 'react';
import { hydrateRoot } from 'react-dom/client';
import { renderToString } from 'react-dom/server';
import { expect, onTestFinished, test, vi } from 'vite-plus/test';
import { cdp } from 'vite-plus/test/browser/context';

import { loadLocale } from '../../i18n';
import { ApplicationDecision } from './ApplicationDecision';

const i18n = await loadLocale('en-GB');

test('tells the day of the decision as the server wrote it, then as it was where the user is', async () => {
  const session = cdp() as unknown as { send: (method: string, params: object) => Promise<void> };
  await session.send('Emulation.setTimezoneOverride', { timezoneId: 'Pacific/Kiritimati' });
  onTestFinished(() => session.send('Emulation.setTimezoneOverride', { timezoneId: '' }));
  const page = (
    <I18nProvider i18n={i18n}>
      <ApplicationDecision decision={{ state: 'approved', decided_at: '2026-12-01T23:30:00Z', reason: null }} />
    </I18nProvider>
  );
  const container = document.createElement('div');
  container.innerHTML = renderToString(page);
  expect(container.textContent).toBe('Your application was approved on 1 December 2026');

  const onRecoverableError = vi.fn();
  const root = await act(async () => hydrateRoot(container, page, { onRecoverableError }));
  onTestFinished(() => root.unmount());

  await expect.poll(() => container.textContent).toBe('Your application was approved on 2 December 2026');
  expect(onRecoverableError).not.toHaveBeenCalled();
});
