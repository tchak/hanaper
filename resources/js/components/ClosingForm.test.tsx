import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../testing/app';
import { ClosingForm } from './ClosingForm';

const drafts = page.getByRole('switch', { name: 'Drafts can still be submitted once the repository is closed' });
const save = page.getByRole('button', { name: 'Save' });

test('sends whether drafts are still accepted, switched on or off', async () => {
  const requests = fakeServer();
  await renderInApp(<ClosingForm path="/repositories/1" acceptsDrafts={false} />);

  await save.click();
  await expect.poll(() => requests.length).toBe(1);
  await drafts.click({ force: true });
  await save.click();
  await expect.poll(() => requests.length).toBe(2);

  expect(requests).toEqual([
    { method: 'patch', url: '/repositories/1/closing', data: { accepts_drafts_once_closed: false } },
    { method: 'patch', url: '/repositories/1/closing', data: { accepts_drafts_once_closed: true } },
  ]);
});
