import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../../testing/app';
import { RecentlyMoved } from './RecentlyMoved';

test('undoes the move of the application it is next to', async () => {
  const requests = fakeServer();
  const moved = { team: 'Seniors', undone_until: '2026-12-26T14:30:00Z' };
  await renderInApp(
    <RecentlyMoved
      repositoryId="grant"
      applications={[
        { ...moved, id: 'ada', submitted_by: 'ada@example.com' },
        { ...moved, id: 'grace', submitted_by: 'grace@example.com' },
      ]}
    />,
  );

  await page
    .getByRole('listitem')
    .filter({ hasText: 'grace@example.com' })
    .getByRole('button', { name: 'Undo' })
    .click();

  await expect
    .poll(() => requests)
    .toMatchObject([{ method: 'delete', url: '/repositories/grant/applications/grace/handover' }]);
});
