import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../testing/app';
import { ApplicationLabelsMenu } from './ApplicationLabelsMenu';
import type { Label } from './LabelBadge';

const labels: Label[] = [
  { id: 'urgent', name: 'Urgent', color: 'red' },
  { id: 'complete', name: 'Complete', color: 'green' },
  { id: 'archive', name: 'Archive', color: 'gray' },
];

const action = '/repositories/grant/applications/ada/labels';

test('puts on the label that is ticked', async () => {
  const requests = fakeServer();
  await renderInApp(<ApplicationLabelsMenu action={action} labels={labels} chosen={[labels[2]]} />);

  await page.getByRole('button', { name: 'Labels' }).click();
  await page.getByRole('menuitemcheckbox', { name: 'Urgent' }).click();

  await expect.poll(() => requests).toMatchObject([{ method: 'post', url: action, data: { label_id: 'urgent' } }]);
});

test('takes off the label that is unticked', async () => {
  const requests = fakeServer();
  await renderInApp(<ApplicationLabelsMenu action={action} labels={labels} chosen={[labels[2]]} />);

  await page.getByRole('button', { name: 'Labels' }).click();
  await page.getByRole('menuitemcheckbox', { name: 'Archive' }).click();

  await expect.poll(() => requests).toMatchObject([{ method: 'delete', url: `${action}/archive` }]);
});

test('finds the labels by what is typed', async () => {
  const requests = fakeServer();
  await renderInApp(<ApplicationLabelsMenu action={action} labels={labels} chosen={[labels[2]]} />);

  await page.getByRole('button', { name: 'Labels' }).click();
  await page.getByRole('searchbox', { name: 'Search labels' }).fill('COMP');

  await expect.element(page.getByRole('menuitemcheckbox', { name: 'Complete' })).toBeVisible();
  await expect.element(page.getByRole('menuitemcheckbox', { name: 'Urgent' })).not.toBeInTheDocument();

  await page.getByRole('menuitemcheckbox', { name: 'Complete' }).click();

  await expect.poll(() => requests).toMatchObject([{ method: 'post', url: action, data: { label_id: 'complete' } }]);

  await page.getByRole('searchbox', { name: 'Search labels' }).fill('nothing like it');

  await expect.element(page.getByText('No label found.')).toBeVisible();
});
