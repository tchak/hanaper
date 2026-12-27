import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../testing/app';
import { Button } from './Button';
import { ConfirmDialog } from './ConfirmDialog';
import { TextField } from './TextField';

const dialog = page.getByRole('alertdialog', { name: 'Delete this team?' });

function open() {
  return renderInApp(
    <ConfirmDialog
      trigger={<Button>Delete</Button>}
      title="Delete this team?"
      confirmLabel="Delete team"
      action="/teams/reviewers"
      method="delete"
      fields={<TextField name="reason" label="Reason" />}
    >
      Its members will lose their access.
    </ConfirmDialog>,
  );
}

test('sends the request with its fields once it is confirmed, then closes on a page that stayed', async () => {
  const requests = fakeServer();
  await open();

  await page.getByRole('button', { name: 'Delete' }).click();
  await expect.element(dialog.getByText('Its members will lose their access.')).toBeVisible();
  await dialog.getByRole('textbox', { name: 'Reason (optional)' }).fill('Merged');
  await dialog.getByRole('button', { name: 'Delete team' }).click();

  await expect
    .poll(() => requests)
    .toMatchObject([{ method: 'delete', url: '/teams/reviewers', data: { reason: 'Merged' } }]);
  await expect.element(dialog).not.toBeInTheDocument();
  await expect.element(page.getByRole('button', { name: 'Delete' })).toHaveFocus();
});

test('stays open on what the server refuses of a field', async () => {
  fakeServer({ reason: 'Say why the team is deleted.' });
  await open();

  await page.getByRole('button', { name: 'Delete' }).click();
  await dialog.getByRole('button', { name: 'Delete team' }).click();

  await expect
    .element(dialog.getByRole('textbox', { name: 'Reason (optional)' }))
    .toHaveAccessibleDescription('Say why the team is deleted.');
  await expect.element(dialog.getByRole('button', { name: 'Delete team' })).toBeEnabled();
});

test('sends nothing once it is cancelled', async () => {
  const requests = fakeServer();
  await open();

  await page.getByRole('button', { name: 'Delete' }).click();
  await dialog.getByRole('button', { name: 'Cancel' }).click();

  await expect.element(dialog).not.toBeInTheDocument();
  expect(requests).toEqual([]);
});
