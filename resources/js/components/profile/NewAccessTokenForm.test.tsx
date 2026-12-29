import { expect, onTestFinished, test, vi } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { fakeEndpoint, fakeServer, renderInApp } from '../../testing/app';
import { NewAccessTokenForm } from './NewAccessTokenForm';

const choices = {
  organizations: {
    picked: [
      { id: 'acme', label: 'Acme' },
      { id: 'globex', label: 'Globex' },
    ],
    repositories: [
      { id: 'housing', label: 'Housing grants · Acme' },
      { id: 'parking', label: 'Parking permits · Globex' },
    ],
  },
  teams: { picked: [{ id: 'reviewers', label: 'Reviewers · Acme' }], repositories: [] },
  applications: { picked: [], repositories: [] },
};

const group = (name: string) => page.getByRole('radiogroup', { name });
const choose = (groupName: string, option: string) =>
  group(groupName).getByRole('radio', { name: option }).click({ force: true });

async function fillIn() {
  await page.getByRole('textbox', { name: 'Token name' }).fill('Back office export');
}

/** The user confirmed it is them a moment ago, so the form isn't held up asking. */
const alreadyConfirmed = () =>
  fakeEndpoint('/profile/confirmation', () => ({ data: { confirmed: true, has_passkeys: false } }));

const create = () => page.getByRole('button', { name: 'Create token' }).click();

test('gives a kind in part, with only what is picked, or all of it', async () => {
  fakeServer();
  alreadyConfirmed();
  const requests = fakeEndpoint('/profile/tokens', () => ({ data: { token: 'hnp_secret' } }));
  await renderInApp(<NewAccessTokenForm choices={choices} />);

  await expect.element(group('Which organisations')).not.toBeInTheDocument();

  await fillIn();
  await choose('Access to organisations', 'Read');
  await choose('Which organisations', 'Only those I pick');
  await page.getByRole('checkbox', { name: 'Globex' }).click({ force: true });
  await choose('Access to teams', 'Read and write');
  await choose('Which teams', 'All my teams, including those I join later');
  await choose('Expires after', '7 days');
  await create();

  await expect.poll(() => requests).toHaveLength(1);
  expect(requests[0]?.data).toEqual({
    name: 'Back office export',
    lifetime: 'week',
    organizations: { permission: 'read', reach: 'picked', ids: ['globex'], repository_ids: [] },
    teams: { permission: 'write', reach: 'all', ids: [], repository_ids: [] },
    applications: { permission: null, reach: 'picked', ids: [], repository_ids: [] },
  });
});

test('gives all of a kind the user has none of yet, those that come later', async () => {
  fakeServer();
  alreadyConfirmed();
  const requests = fakeEndpoint('/profile/tokens', () => ({ data: { token: 'hnp_secret' } }));
  await renderInApp(<NewAccessTokenForm choices={choices} />);

  await fillIn();
  await choose('Access to applications', 'Read and write');
  await expect.element(group('Which applications')).not.toBeInTheDocument();
  await create();

  await expect.poll(() => requests).toHaveLength(1);
  expect(requests[0]?.data).toMatchObject({
    applications: { permission: 'write', reach: 'all', ids: [], repository_ids: [] },
  });
});

test('keeps a token that reaches all of a kind to 30 days at most', async () => {
  fakeServer();
  alreadyConfirmed();
  const requests = fakeEndpoint('/profile/tokens', () => ({ data: { token: 'hnp_secret' } }));
  await renderInApp(<NewAccessTokenForm choices={choices} />);

  await fillIn();
  await choose('Expires after', '1 year');
  await choose('Access to organisations', 'Read');
  await choose('Which organisations', 'All my organisations, including those I join later');

  await expect.element(group('Expires after').getByRole('radio', { name: '30 days' })).toBeChecked();
  await expect.element(group('Expires after').getByRole('radio', { name: '1 year' })).toBeDisabled();
  await create();

  await expect.poll(() => requests).toHaveLength(1);
  expect(requests[0]?.data).toMatchObject({ lifetime: 'month' });
});

test('narrows a kind to the repositories picked, when it has some', async () => {
  fakeServer();
  alreadyConfirmed();
  const requests = fakeEndpoint('/profile/tokens', () => ({
    status: 422,
    data: { errors: { 'organizations.repository_ids': 'Pick only repositories of organisations you belong to.' } },
  }));
  await renderInApp(<NewAccessTokenForm choices={choices} />);

  await fillIn();
  await choose('Access to teams', 'Read');
  await expect
    .element(group('Which teams').getByRole('radio', { name: 'Only the repositories I pick to review' }))
    .not.toBeInTheDocument();

  await choose('Access to organisations', 'Read and write');
  await choose('Which organisations', 'Only those I pick');
  await page.getByRole('checkbox', { name: 'Acme' }).click({ force: true });
  await choose('Which organisations', 'Only some of their repositories');
  await page.getByRole('checkbox', { name: 'Parking permits · Globex' }).click({ force: true });
  await create();

  await expect.poll(() => requests).toHaveLength(1);
  expect(requests[0]?.data).toMatchObject({
    organizations: { permission: 'write', reach: 'repositories', ids: [], repository_ids: ['parking'] },
  });
  await expect
    .element(page.getByRole('group', { name: 'Repositories it manages' }))
    .toHaveAccessibleDescription(/Pick only repositories of organisations you belong to\./);
});

test('shows the token once it is created, in place of the form', async () => {
  fakeServer();
  alreadyConfirmed();
  fakeEndpoint('/profile/tokens', () => ({ data: { token: 'hnp_secret' } }));
  await renderInApp(<NewAccessTokenForm choices={choices} />);

  await fillIn();
  await choose('Access to organisations', 'Read');
  await choose('Which organisations', 'All my organisations, including those I join later');
  await create();

  await expect.element(page.getByText('hnp_secret')).toBeVisible();
  await expect.element(page.getByRole('button', { name: 'Create token' })).not.toBeInTheDocument();
  await expect.element(page.getByRole('link', { name: 'Done' })).toHaveAttribute('href', '/profile/tokens');
});

test('says so when the browser refuses to copy the token', async () => {
  fakeServer();
  alreadyConfirmed();
  fakeEndpoint('/profile/tokens', () => ({ data: { token: 'hnp_secret' } }));
  const refused = vi.spyOn(navigator.clipboard, 'writeText').mockRejectedValue(new DOMException('', 'NotAllowedError'));
  onTestFinished(() => refused.mockRestore());
  await renderInApp(<NewAccessTokenForm choices={choices} />);

  await fillIn();
  await choose('Access to organisations', 'Read');
  await choose('Which organisations', 'All my organisations, including those I join later');
  await create();
  await page.getByRole('button', { name: 'Copy' }).click();

  await expect
    .element(page.getByRole('alert'))
    .toHaveTextContent("Your browser didn't let the token be copied. Select it and copy it yourself.");
  await expect.element(page.getByRole('button', { name: 'Copy' })).toBeVisible();
});

test('puts what the server refuses under its field', async () => {
  fakeServer();
  alreadyConfirmed();
  fakeEndpoint('/profile/tokens', () => ({
    status: 422,
    data: {
      errors: {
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
    .element(page.getByRole('group', { name: 'Organisations it reaches' }))
    .toHaveAccessibleDescription(/Pick only organisations you belong to\./);
});

test('creates nothing unless the user confirms it is them', async () => {
  fakeServer();
  fakeEndpoint('/profile/confirmation', () => ({ data: { confirmed: false, has_passkeys: false } }));
  const requests = fakeEndpoint('/profile/tokens', () => ({ data: { token: 'hnp_secret' } }));
  await renderInApp(<NewAccessTokenForm choices={choices} />);

  await fillIn();
  await choose('Access to organisations', 'Read');
  await choose('Which organisations', 'All my organisations, including those I join later');
  await create();

  const dialog = page.getByRole('dialog', { name: "Confirm it's you" });
  await expect.element(dialog.getByLabelText('Current password')).toBeVisible();
  await dialog.getByRole('button', { name: 'Cancel' }).click();

  await expect.element(dialog).not.toBeInTheDocument();
  expect(requests).toHaveLength(0);
});

test('creates one token, however many times it is submitted while the server is asked who it is', async () => {
  fakeServer();
  const { promise, resolve } = Promise.withResolvers<void>();
  const confirmations = fakeEndpoint('/profile/confirmation', async () => {
    await promise;

    return { data: { confirmed: true, has_passkeys: false } };
  });
  const requests = fakeEndpoint('/profile/tokens', () => ({ data: { token: 'hnp_secret' } }));
  await renderInApp(<NewAccessTokenForm choices={choices} />);

  await fillIn();
  await userEvent.keyboard('{Enter}');
  await userEvent.keyboard('{Enter}');
  await expect.poll(() => confirmations).toHaveLength(1);
  resolve();

  await expect.element(page.getByText('hnp_secret')).toBeVisible();
  expect(confirmations).toHaveLength(1);
  expect(requests).toHaveLength(1);
});

test('says why no token is created, when trying again would change nothing', async () => {
  fakeServer();
  alreadyConfirmed();
  let status = 409;
  fakeEndpoint('/profile/tokens', () => ({ status, data: {} }));
  await renderInApp(<NewAccessTokenForm choices={choices} />);

  await fillIn();
  await create();
  await expect
    .element(page.getByRole('alert'))
    .toHaveTextContent('You have as many access tokens as an account can hold. Revoke one first.');

  status = 429;
  await create();
  await expect.element(page.getByRole('alert')).toHaveTextContent('Too many attempts. Wait a minute and try again.');
});
