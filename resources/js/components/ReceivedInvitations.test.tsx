import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../testing/app';
import { type ReceivedInvitation, ReceivedInvitations } from './ReceivedInvitations';

function invitation(changes: Partial<ReceivedInvitation> = {}): ReceivedInvitation {
  return {
    id: 'invitation',
    expires_at: '2026-12-26T12:00:00Z',
    invited_by: 'abigail@example.com',
    name: 'Acme',
    url: '/organizations/acme/invitations/invitation',
    ...changes,
  };
}

test('accepts an invitation at its own URL', async () => {
  const requests = fakeServer();
  await renderInApp(<ReceivedInvitations invitations={[invitation()]} />);

  await page.getByRole('button', { name: 'Accept the invitation to join Acme' }).click();

  await expect
    .poll(() => requests)
    .toMatchObject([{ method: 'post', url: '/organizations/acme/invitations/invitation/acceptance' }]);
});

test('declines an invitation only once the user confirms it', async () => {
  const requests = fakeServer();
  await renderInApp(<ReceivedInvitations invitations={[invitation()]} />);

  await page.getByRole('button', { name: 'Decline the invitation to join Acme' }).click();
  expect(requests).toHaveLength(0);

  await page.getByRole('button', { name: 'Decline invitation' }).click();

  await expect
    .poll(() => requests)
    .toMatchObject([{ method: 'post', url: '/organizations/acme/invitations/invitation/rejection' }]);
});
