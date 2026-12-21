import type { ComponentProps } from 'react';
import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../../testing/app';
import type { SchemaNode } from '../schema/types';
import { DecisionDialog } from './DecisionDialog';
import type { Lacking } from './pages';

const action = '/repositories/grant/applications/ada/decision';

async function open(props: Partial<ComponentProps<typeof DecisionDialog>> = {}) {
  await renderInApp(
    <DecisionDialog
      action={action}
      email="ada@example.com"
      missing={[]}
      problems={[]}
      hasAssessment={false}
      {...props}
    />,
  );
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

const node = (id: string, type: SchemaNode['type'], label: string): SchemaNode => ({
  id,
  type,
  label,
  description: null,
  audience: 'reviewers',
  edits: 0,
  children: [],
});
const lacking: Lacking[] = [
  {
    page: node('about', 'page', 'About you'),
    lacks: [{ field: node('score', 'integer', 'Score'), lacks: 'required', rows: 1 }],
  },
];

test('leaves nothing to decide until the reviewers have answered what they have to', async () => {
  await open({ missing: lacking });

  await expect.element(page.getByText('Score: has to be answered')).toBeVisible();
  await expect.element(page.getByRole('button', { name: 'Approve' })).not.toBeInTheDocument();
});

test('tells what else is wrong, and what is not submitted, without holding the decision back', async () => {
  await open({ problems: lacking, hasAssessment: true });

  await expect.element(page.getByText("Some answers don't meet what the form asks for")).toBeVisible();
  await expect.element(page.getByText(/that you haven't submitted/)).toBeVisible();
  await expect.element(page.getByRole('button', { name: 'Approve' })).toBeVisible();
});
