import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../../testing/app';
import { ReviewActions } from './ReviewActions';

const path = '/repositories/grant/applications/ada';
const none = { start_review: false, cancel_review: false, decide: false, reopen_review: false };

test('takes the decision back for the reason given', async () => {
  const requests = fakeServer();
  await renderInApp(<ReviewActions path={path} email="ada@example.com" can={{ ...none, reopen_review: true }} />);

  await page.getByRole('button', { name: 'Reopen review' }).click();
  await page.getByRole('textbox', { name: 'Reason' }).fill('Decided too soon.');
  await page.getByRole('alertdialog').getByRole('button', { name: 'Reopen review' }).click();

  await expect
    .poll(() => requests)
    .toMatchObject([{ method: 'delete', url: `${path}/decision`, data: { reason: 'Decided too soon.' } }]);
});
