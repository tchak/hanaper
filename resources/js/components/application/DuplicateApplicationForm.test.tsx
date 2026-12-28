import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../../testing/app';
import { DuplicateApplicationForm } from './DuplicateApplicationForm';

const duplicate = page.getByRole('button', { name: 'Duplicate' });
const formHasChanged = page.getByText(/The form has changed/);
const owners = [
  { id: '1', email: 'ada@example.com' },
  { id: '2', email: 'grace@example.com' },
];

test('copies the answers and keeps every owner unless told otherwise', async () => {
  const requests = fakeServer();
  await renderInApp(<DuplicateApplicationForm path="/applications/1" owners={owners} hasOtherForm={false} />);

  await expect.element(formHasChanged).not.toBeInTheDocument();
  await duplicate.click();

  await expect
    .poll(() => requests)
    .toEqual([
      { method: 'post', url: '/applications/1/duplicate', data: { copies_answers: true, owners: ['1', '2'] } },
    ]);
});

test('starts empty, and leaves out the owners who are unticked', async () => {
  const requests = fakeServer();
  await renderInApp(<DuplicateApplicationForm path="/applications/1" owners={owners} hasOtherForm />);

  await expect.element(formHasChanged).toBeVisible();
  await page.getByRole('radio', { name: 'Start with an empty form' }).click({ force: true });
  await expect.element(formHasChanged).not.toBeInTheDocument();
  await page.getByRole('checkbox', { name: 'ada@example.com' }).click({ force: true });
  await duplicate.click();

  await expect.poll(() => requests.map(({ data }) => data)).toEqual([{ copies_answers: false, owners: ['2'] }]);
});

test('asks nothing about the owners of an application that has no other', async () => {
  const requests = fakeServer();
  await renderInApp(<DuplicateApplicationForm path="/applications/1" owners={[]} hasOtherForm={false} />);

  await expect.element(page.getByText('Owners to keep')).not.toBeInTheDocument();
  await duplicate.click();

  await expect.poll(() => requests.map(({ data }) => data)).toEqual([{ copies_answers: true, owners: [] }]);
});
