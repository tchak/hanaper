import { useState } from 'react';
import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeEndpoint, fakeServer, renderInApp } from '../testing/app';
import { useIdentityConfirmation } from './ConfirmIdentity';

/** An action that only goes ahead once the user has confirmed it is them, and says whether it did. */
function Action() {
  const { ensureConfirmed, dialog } = useIdentityConfirmation();
  const [outcome, setOutcome] = useState('');

  return (
    <>
      <button
        type="button"
        onClick={() => void ensureConfirmed().then((ok) => setOutcome(ok ? 'went ahead' : 'gave up'))}
      >
        Act
      </button>
      <output>{outcome}</output>
      {dialog}
    </>
  );
}

/** Stands for the server: what it says of the session, and how it answers a password. */
function confirmation({ confirmed = false, hasPasskeys = false } = {}) {
  return fakeEndpoint('/profile/confirmation', ({ method, data }) => {
    if (method.toLowerCase() === 'get') return { data: { confirmed, has_passkeys: hasPasskeys } };

    return (data as { current_password: string }).current_password === 'secret'
      ? { data: {} }
      : { status: 422, data: { errors: { current_password: 'The password is incorrect.' } } };
  });
}

const dialog = () => page.getByRole('dialog', { name: "Confirm it's you" });
const act = () => page.getByRole('button', { name: 'Act' }).click();

test('goes ahead without asking a user who confirmed a moment ago', async () => {
  fakeServer();
  confirmation({ confirmed: true });
  await renderInApp(<Action />);

  await act();

  await expect.element(page.getByText('went ahead')).toBeVisible();
  await expect.element(dialog()).not.toBeInTheDocument();
});

test('offers a passkey first, and the password instead', async () => {
  fakeServer();
  confirmation({ hasPasskeys: true });
  await renderInApp(<Action />);

  await act();

  await expect.element(dialog().getByRole('button', { name: 'Use your passkey' })).toBeVisible();
  await expect.element(dialog().getByLabelText('Current password')).not.toBeInTheDocument();

  await dialog().getByRole('button', { name: 'Use your password instead' }).click();

  await expect.element(dialog().getByLabelText('Current password')).toBeVisible();
});

test('goes ahead once the password is right, telling a wrong one under its field', async () => {
  fakeServer();
  const requests = confirmation();
  await renderInApp(<Action />);

  await act();

  await expect.element(dialog().getByRole('button', { name: 'Use your passkey' })).not.toBeInTheDocument();
  await dialog().getByLabelText('Current password').fill('wrong');
  await dialog().getByRole('button', { name: 'Confirm' }).click();

  await expect
    .element(dialog().getByLabelText('Current password'))
    .toHaveAccessibleDescription(/The password is incorrect\./);
  await expect.element(dialog().getByLabelText('Current password')).toHaveValue('');

  await dialog().getByLabelText('Current password').fill('secret');
  await dialog().getByRole('button', { name: 'Confirm' }).click();

  await expect.element(page.getByText('went ahead')).toBeVisible();
  await expect.element(dialog()).not.toBeInTheDocument();
  expect(requests.at(-1)?.data).toEqual({ current_password: 'secret' });
});

test('gives up when the user cancels', async () => {
  fakeServer();
  confirmation();
  await renderInApp(<Action />);

  await act();
  await dialog().getByRole('button', { name: 'Cancel' }).click();

  await expect.element(page.getByText('gave up')).toBeVisible();
  await expect.element(dialog()).not.toBeInTheDocument();
});
