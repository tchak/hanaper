import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../../testing/app';
import { ReviewActions } from './ReviewActions';

const path = '/repositories/grant/applications/ada';
const decision = { missing: [], problems: [], hasAssessment: false };
const none = { start_review: false, cancel_review: false, decide: false, reopen_review: false };

test('takes the decision back for the reason given', async () => {
  const requests = fakeServer();
  await renderInApp(
    <ReviewActions
      path={path}
      email="ada@example.com"
      can={{ ...none, reopen_review: true }}
      hasCorrection={false}
      decision={decision}
    />,
  );

  await page.getByRole('button', { name: 'Reopen review' }).click();
  await page.getByRole('textbox', { name: 'Reason' }).fill('Decided too soon.');
  await page.getByRole('alertdialog').getByRole('button', { name: 'Reopen review' }).click();

  await expect
    .poll(() => requests)
    .toMatchObject([{ method: 'delete', url: `${path}/decision`, data: { reason: 'Decided too soon.' } }]);
});

test('asks before the review discards the corrections the reviewer has not sent', async () => {
  const requests = fakeServer();
  await renderInApp(
    <ReviewActions
      path={path}
      email="ada@example.com"
      can={{ ...none, start_review: true }}
      hasCorrection
      decision={decision}
    />,
  );

  await page.getByRole('button', { name: 'Start review' }).click();
  expect(requests).toEqual([]);
  await page.getByRole('button', { name: 'Discard and start review' }).click();

  await expect.poll(() => requests).toMatchObject([{ method: 'post', url: `${path}/review` }]);
});
