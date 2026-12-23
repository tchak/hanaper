import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../../testing/app';
import { ChooseLanguage } from './ChooseLanguage';

test('sends the language that was chosen, from the one the page is in', async () => {
  const requests = fakeServer();
  await renderInApp(<ChooseLanguage />);

  await page.getByRole('button', { name: 'English Language' }).click();
  await page.getByRole('option', { name: 'Français' }).click();
  await page.getByRole('button', { name: 'Change language' }).click();

  await expect.poll(() => requests).toEqual([{ method: 'put', url: '/profile/locale', data: { locale: 'fr' } }]);
});
