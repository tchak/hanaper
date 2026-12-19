import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../../testing/app';
import { DecisionDialog } from './DecisionDialog';

const action = '/repositories/grant/applications/ada/decision';

async function open() {
  await renderInApp(<DecisionDialog action={action} email="ada@example.com" />);
  await page.getByRole('button', { name: 'Make a decision' }).click();
}

test('sends the decision with its reason', async () => {
  const requests = fakeServer();
  await open();

  await page.getByRole('button', { name: 'Reject' }).click();
  await page.getByRole('textbox', { name: 'Reason' }).fill('The budget is spent.');
  await page.getByRole('button', { name: 'Confirm decision' }).click();

  await expect
    .poll(() => requests)
    .toMatchObject([{ method: 'post', url: action, data: { decision: 'rejected', reason: 'The budget is spent.' } }]);
  await expect.element(page.getByRole('dialog')).not.toBeInTheDocument();
});

test('shows why the server refused the reason, and stays open', async () => {
  fakeServer({ reason: 'The reason field is required.' });
  await open();

  await page.getByRole('button', { name: 'Dismiss' }).click();
  await page.getByRole('button', { name: 'Confirm decision' }).click();

  await expect.element(page.getByText('The reason field is required.')).toBeVisible();
  await expect
    .element(page.getByRole('heading', { name: 'Dismiss the application from ada@example.com' }))
    .toBeVisible();
});

test('keeps the reason when another decision is chosen instead', async () => {
  const requests = fakeServer();
  await open();

  await page.getByRole('button', { name: 'Reject' }).click();
  await page.getByRole('textbox', { name: 'Reason' }).fill('Sent twice.');
  await page.getByRole('button', { name: 'Back' }).click();
  await page.getByRole('button', { name: 'Dismiss' }).click();

  await expect.element(page.getByRole('textbox', { name: 'Reason' })).toHaveValue('Sent twice.');

  await page.getByRole('button', { name: 'Confirm decision' }).click();

  await expect.poll(() => requests).toMatchObject([{ data: { decision: 'dismissed', reason: 'Sent twice.' } }]);
});

test('starts again from the choice once closed', async () => {
  fakeServer();
  await open();

  await page.getByRole('button', { name: 'Approve' }).click();
  // An approval goes without a reason.
  await page.getByRole('textbox', { name: 'Reason (optional)' }).fill('All good.');
  await page.getByRole('button', { name: 'Back' }).click();
  await page.getByRole('button', { name: 'Cancel' }).click();
  await page.getByRole('button', { name: 'Make a decision' }).click();
  await page.getByRole('button', { name: 'Approve' }).click();

  await expect.element(page.getByRole('textbox', { name: 'Reason (optional)' })).toHaveValue('');
});
