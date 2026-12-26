import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../../testing/app';
import { MoveToTeam, RestoreAutomaticRouting } from './HandoverActions';

const path = '/repositories/grant/applications/ada';

test('moves the application to the team that is picked', async () => {
  const requests = fakeServer();
  await renderInApp(
    <MoveToTeam
      path={path}
      teams={[
        { id: 'juniors', name: 'Juniors' },
        { id: 'seniors', name: 'Seniors' },
      ]}
    />,
  );

  await page.getByRole('button', { name: 'Move to another team' }).click();
  await page.getByRole('button', { name: /Team/ }).click();
  await page.getByRole('option', { name: 'Seniors' }).click();
  await page.getByRole('button', { name: 'Move', exact: true }).click();

  await expect
    .poll(() => requests)
    .toMatchObject([{ method: 'post', url: `${path}/handover`, data: { team_id: 'seniors' } }]);
});

test('tells where automatic routing takes the application before it does', async () => {
  const requests = fakeServer();
  await renderInApp(<RestoreAutomaticRouting path={path} team="Seniors" automaticTeam="Juniors" />);

  await page.getByRole('button', { name: 'Return to automatic routing' }).click();
  await expect.element(page.getByText(/go to the Juniors team at once/)).toBeVisible();
  expect(requests).toEqual([]);
  await page.getByRole('alertdialog').getByRole('button', { name: 'Return to automatic routing' }).click();

  await expect.poll(() => requests).toMatchObject([{ method: 'post', url: `${path}/automatic-routing` }]);
});
