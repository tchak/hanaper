import { I18nProvider } from '@lingui/react';
import { act } from 'react';
import { hydrateRoot } from 'react-dom/client';
import { renderToString } from 'react-dom/server';
import { expect, onTestFinished, test, vi } from 'vite-plus/test';
import { cdp } from 'vite-plus/test/browser/context';

import { loadLocale } from './i18n';
import { useDates } from './useDates';

const i18n = await loadLocale('en-GB');

function Moment() {
  return <p>{useDates({ dateStyle: 'long' }).format(new Date('2026-12-26T23:30:00Z'))}</p>;
}

test('has the browser say what the server wrote, then the date it is where the user is', async () => {
  const session = cdp() as unknown as { send: (method: string, params: object) => Promise<void> };
  await session.send('Emulation.setTimezoneOverride', { timezoneId: 'Pacific/Kiritimati' });
  onTestFinished(() => session.send('Emulation.setTimezoneOverride', { timezoneId: '' }));
  const page = (
    <I18nProvider i18n={i18n}>
      <Moment />
    </I18nProvider>
  );
  const container = document.createElement('div');
  container.innerHTML = renderToString(page);
  expect(container.textContent).toBe('26 December 2026');

  const onRecoverableError = vi.fn();
  const root = await act(async () => hydrateRoot(container, page, { onRecoverableError }));
  onTestFinished(() => root.unmount());

  await expect.poll(() => container.textContent).toBe('27 December 2026');
  expect(onRecoverableError).not.toHaveBeenCalled();
});
