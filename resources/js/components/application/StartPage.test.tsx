import { expect, onTestFinished, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import Create from '../../pages/Applications/Create';
import { fakeServer, renderInApp } from '../../testing/app';

test('starts an application with the answers of the link', async () => {
  const before = location.href;
  const link = '/start/grants?answers%5Br574%5D=Paris';
  history.replaceState(history.state, '', link);
  onTestFinished(() => history.replaceState(history.state, '', before));
  const requests = fakeServer();

  await renderInApp(
    <Create
      title="Apply to Grants"
      accepts_applications
      is_filled_in
      repository={{ name: 'Grants', description: null, closes_at: null, accepts_drafts_once_closed: false }}
    />,
  );
  await expect.element(page.getByText(/^The link you followed fills in part of the form/)).toBeVisible();
  await page.getByRole('button', { name: 'Start a new application' }).click();

  await expect.poll(() => requests.map(({ method, url }) => [method, url])).toEqual([['post', link]]);
});
