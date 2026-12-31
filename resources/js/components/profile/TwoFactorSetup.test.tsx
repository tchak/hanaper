import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeEndpoint, fakeServer, renderInApp } from '../../testing/app';
import { TwoFactorSetup, type TwoFactorSetupProps } from './TwoFactorSetup';

const off: TwoFactorSetupProps = {
  enabledAt: null,
  setup: null,
  recoveryCodes: null,
  mustKeep: false,
  next: null,
  canSkip: false,
};
const pending = { ...off, setup: { qr_code: '<svg viewBox="0 0 1 1"></svg>', key: 'JBSWY3DPEHPK3PXP' } };
const on = { ...off, enabledAt: '2026-12-11T10:00:00Z' };

/** Stands for a session whose user confirmed it is them a moment ago. */
function confirmed() {
  return fakeEndpoint('/profile/confirmation', () => ({ data: { confirmed: true, has_passkeys: false } }));
}

const turnOff = page.getByRole('button', { name: 'Turn off two-factor authentication' });

test('offers no way around the setup to a user who came for it', async () => {
  fakeServer();
  await renderInApp(<TwoFactorSetup {...off} />);

  await expect.element(page.getByRole('button', { name: 'Set up' })).toBeVisible();
  await expect.element(page.getByRole('link', { name: 'Skip for now' })).not.toBeInTheDocument();
});

test('lets a user who was offered the setup on their way to a page skip it', async () => {
  fakeServer();
  await renderInApp(<TwoFactorSetup {...off} next="/applications" canSkip />);

  await expect.element(page.getByRole('link', { name: 'Skip for now' })).toHaveAttribute('href', '/applications');
});

test('holds at the setup a user who was sent there from a page that takes it', async () => {
  fakeServer();
  await renderInApp(<TwoFactorSetup {...off} next="/organizations/create" />);

  await expect.element(page.getByRole('button', { name: 'Set up' })).toBeVisible();
  await expect.element(page.getByRole('link', { name: 'Skip for now' })).not.toBeInTheDocument();
});

test('starts the setup once the user has confirmed it is them', async () => {
  const requests = fakeServer();
  confirmed();
  await renderInApp(<TwoFactorSetup {...off} />);

  await page.getByRole('button', { name: 'Set up' }).click();

  await expect.poll(() => requests).toEqual([{ method: 'post', url: '/profile/two-factor', data: {} }]);
});

test('sends the code of the authenticator, and shows what the server says of it', async () => {
  const requests = fakeServer({ code: 'The provided two-factor authentication code was invalid.' });
  confirmed();
  await renderInApp(<TwoFactorSetup {...pending} />);

  await expect.element(page.getByText('JBSWY3DPEHPK3PXP')).toBeVisible();
  await page.getByLabelText('Authentication code').fill('123456');
  await page.getByRole('button', { name: 'Turn on' }).click();

  await expect
    .poll(() => requests)
    .toEqual([{ method: 'post', url: '/profile/two-factor/confirmation', data: { code: '123456' } }]);
  await expect.element(page.getByText('The provided two-factor authentication code was invalid.')).toBeVisible();
});

test('shows the recovery codes it is given', async () => {
  fakeServer();
  await renderInApp(<TwoFactorSetup {...on} recoveryCodes={['aaaaa-bbbbb', 'ccccc-ddddd']} next="/teams" />);

  const codes = page.getByRole('list', { name: 'Recovery codes' });

  await expect.element(codes.getByText('aaaaa-bbbbb')).toBeVisible();
  await expect.element(codes.getByText('ccccc-ddddd')).toBeVisible();
  await expect.element(page.getByRole('link', { name: 'Continue' })).toHaveAttribute('href', '/teams');
});

test('lets a user who belongs nowhere turn it off', async () => {
  fakeServer();
  await renderInApp(<TwoFactorSetup {...on} />);

  await expect.element(turnOff).toBeVisible();
});

test('lets a member replace their authenticator, but not turn it off', async () => {
  fakeServer();
  await renderInApp(<TwoFactorSetup {...on} mustKeep />);

  await expect.element(page.getByRole('button', { name: 'Replace authenticator' })).toBeVisible();
  await expect.element(turnOff).not.toBeInTheDocument();
});
