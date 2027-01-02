import { expect, onTestFinished, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import Create from '../../pages/Applications/Create';
import { fakeServer, renderInApp } from '../../testing/app';
import type { AuthUser } from '../../types';

const startPage = (
  <Create
    title="Apply to Grants"
    accepts_applications
    is_filled_in
    statistics_url="/start/grants/statistics"
    repository={{ name: 'Grants', description: null, closes_at: null, accepts_drafts_once_closed: false }}
  />
);

const user: AuthUser = { id: '1', email: 'ada@example.com', is_administrator: false };

test('starts an application with the answers of the link', async () => {
  const before = location.href;
  const link = '/start/grants?answers%5Br574%5D=Paris';
  history.replaceState(history.state, '', link);
  onTestFinished(() => history.replaceState(history.state, '', before));
  const requests = fakeServer();

  await renderInApp(startPage, { user });
  await expect.element(page.getByText(/^The link you followed fills in part of the form/)).toBeVisible();
  await page.getByRole('button', { name: 'Start a new application' }).click();

  await expect.poll(() => requests.map(({ method, url }) => [method, url])).toEqual([['post', link]]);
});

test('has a guest sign in first', async () => {
  await renderInApp(startPage);

  await expect.element(page.getByRole('link', { name: 'Sign in to start an application' })).toBeVisible();
  await expect.element(page.getByRole('button', { name: 'Start a new application' })).not.toBeInTheDocument();
});
