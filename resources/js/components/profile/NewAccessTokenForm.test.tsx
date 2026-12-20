import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeEndpoint, fakeServer, renderInApp } from '../../testing/app';
import { NewAccessTokenForm } from './NewAccessTokenForm';

const choices = {
  organizations: [
    { id: 'acme', label: 'Acme' },
    { id: 'globex', label: 'Globex' },
  ],
  teams: [{ id: 'reviewers', label: 'Reviewers · Acme' }],
  applications: [],
};

const group = (name: string) => page.getByRole('radiogroup', { name });
const choose = (groupName: string, option: string) =>
  group(groupName).getByRole('radio', { name: option }).click({ force: true });

async function fillIn() {
  await page.getByRole('textbox', { name: 'Token name' }).fill('Back office export');
  await page.getByLabelText('Current password').fill('secret');
}

const create = () => page.getByRole('button', { name: 'Create token' }).click();

test('gives a kind in part, with only what is picked, or all of it', async () => {
  fakeServer();
  const requests = fakeEndpoint('/profile/tokens', () => ({ data: { token: 'dn_secret' } }));
  await renderInApp(<NewAccessTokenForm choices={choices} />);

  await expect.element(group('Which organisations')).not.toBeInTheDocument();
  await expect.element(page.getByText("You don't own any application.")).toBeVisible();

  await fillIn();
  await choose('Access to organisations', 'Read');
  await choose('Which organisations', 'Only those I pick');
  await page.getByRole('checkbox', { name: 'Globex' }).click({ force: true });
  await choose('Access to teams', 'Read and write');
  await choose('Which teams', 'All my teams, including those I join later');
  await choose('Expires after', '90 days');
  await create();

  await expect.poll(() => requests).toHaveLength(1);
  expect(requests[0]?.data).toEqual({
    name: 'Back office export',
    current_password: 'secret',
    lifetime: 'quarter',
    organizations: { permission: 'read', all: false, ids: ['globex'] },
    teams: { permission: 'write', all: true, ids: [] },
    applications: { permission: null, all: false, ids: [] },
  });
});

test('shows the token once it is created, in place of the form', async () => {
  fakeServer();
  fakeEndpoint('/profile/tokens', () => ({ data: { token: 'dn_secret' } }));
  await renderInApp(<NewAccessTokenForm choices={choices} />);

  await fillIn();
  await choose('Access to organisations', 'Read');
  await choose('Which organisations', 'All my organisations, including those I join later');
  await create();

  await expect.element(page.getByText('dn_secret')).toBeVisible();
  await expect.element(page.getByRole('button', { name: 'Create token' })).not.toBeInTheDocument();
  await expect.element(page.getByRole('link', { name: 'Done' })).toHaveAttribute('href', '/profile/tokens');
});

test('puts what the server refuses under its field', async () => {
  fakeServer();
  fakeEndpoint('/profile/tokens', () => ({
    status: 422,
    data: {
      errors: {
        current_password: 'The password is incorrect.',
        'organizations.ids': 'Pick only organisations you belong to.',
      },
    },
  }));
  await renderInApp(<NewAccessTokenForm choices={choices} />);

  await fillIn();
  await choose('Access to organisations', 'Read');
  await choose('Which organisations', 'Only those I pick');
  await page.getByRole('checkbox', { name: 'Acme' }).click({ force: true });
  await create();

  await expect
    .element(page.getByLabelText('Current password'))
    .toHaveAccessibleDescription(/The password is incorrect\./);
  await expect
    .element(page.getByRole('group', { name: 'Organisations it reaches' }))
    .toHaveAccessibleDescription(/Pick only organisations you belong to\./);
  await expect.element(page.getByLabelText('Current password')).toHaveValue('');
});
