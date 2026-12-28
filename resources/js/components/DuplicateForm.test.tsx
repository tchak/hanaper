import { expect, onTestFinished, test, vi } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../testing/app';
import { DuplicateForm } from './DuplicateForm';

const duplicate = page.getByRole('button', { name: 'Duplicate' });
const path = page.getByRole('textbox', { name: 'Path' });
const lostConditions = page.getByText(/aren't copied without the form/);

const form = (
  <DuplicateForm
    path="/repositories/1"
    organizationId="2"
    defaults={{ name: 'Copy of Grants', description: 'For research.' }}
    hasUnpublishedChanges={false}
    hasRoutingRules
    closingTimeHasPassed={false}
  />
);

/** Suggests the path for the name the duplicate comes with, and finds nothing wrong with it. */
function suggestPath() {
  const spy = vi
    .spyOn(window, 'fetch')
    .mockImplementation(async (url) =>
      url === '/organizations/2/path-suggestion?name=Copy+of+Grants'
        ? Response.json({ slug: 'copy-of-grants' })
        : new Response(null, { status: 204, headers: { Precognition: 'true', 'Precognition-Success': 'true' } }),
    );
  onTestFinished(() => spy.mockRestore());
}

test('copies everything under a suggested path unless told otherwise', async () => {
  const requests = fakeServer();
  suggestPath();
  await renderInApp(form);

  await expect.element(path).toHaveValue('copy-of-grants');
  await duplicate.click();

  await expect
    .poll(() => requests)
    .toEqual([
      {
        method: 'post',
        url: '/repositories/1/duplicate',
        data: {
          name: 'Copy of Grants',
          description: 'For research.',
          path: 'copy-of-grants',
          copies_form: true,
          copies_teams: true,
          copies_submission: true,
          copies_closing: true,
          copies_labels: true,
        },
      },
    ]);
});

test('leaves out what is switched off, and the conditions along with the form', async () => {
  const requests = fakeServer();
  suggestPath();
  await renderInApp(form);

  await expect.element(path).toHaveValue('copy-of-grants');
  await expect.element(lostConditions).not.toBeInTheDocument();
  await page.getByRole('switch', { name: 'Form' }).click({ force: true });
  await expect.element(lostConditions).toBeVisible();
  await page.getByRole('switch', { name: 'Labels' }).click({ force: true });
  await duplicate.click();

  await expect
    .poll(() => requests.map(({ data }) => data))
    .toEqual([expect.objectContaining({ copies_form: false, copies_teams: true, copies_labels: false })]);
});
