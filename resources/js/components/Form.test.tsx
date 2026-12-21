import { expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { fakeEndpoint, fakeServer, renderInApp, slowServer } from '../testing/app';
import { Button } from './Button';
import { Form } from './Form';
import { TextField } from './TextField';

test('shows what the server refuses on its field, until the field is edited', async () => {
  const requests = fakeServer({ email: 'The address is taken.', name: 'The name is too long.' });
  await renderInApp(
    <Form action="/people" method="post">
      <TextField name="email" label="Email" isRequired />
      <TextField name="name" label="Name" isRequired />
      <Button type="submit">Add</Button>
    </Form>,
  );
  const email = page.getByRole('textbox', { name: 'Email' });
  const name = page.getByRole('textbox', { name: 'Name' });

  await email.fill('ada@example.com');
  await name.fill('Ada');
  await page.getByRole('button', { name: 'Add' }).click();

  await expect.element(email).toHaveAccessibleDescription('The address is taken.');
  await expect.element(name).toHaveAccessibleDescription('The name is too long.');

  // While the field still has the focus: the error going any later would move the button from under a click.
  await email.fill('grace@example.com');

  await expect.element(page.getByText('The address is taken.')).not.toBeInTheDocument();
  await expect.element(email).toHaveFocus();
  await expect.element(name).toHaveAccessibleDescription('The name is too long.');

  await page.getByRole('button', { name: 'Add' }).click();

  await expect.poll(() => requests).toMatchObject([{}, { url: '/people', data: { email: 'grace@example.com' } }]);
});

test('is sent once, however many times Enter is pressed, and again once it was answered', async () => {
  const { requests, answer } = slowServer();
  await renderInApp(
    <Form action="/teams" method="post">
      {({ processing }) => (
        <>
          <TextField name="name" label="Name" isRequired />
          <Button type="submit" isPending={processing}>
            Create
          </Button>
        </>
      )}
    </Form>,
  );

  await page.getByRole('textbox', { name: 'Name' }).fill('Reviewers');
  await userEvent.keyboard('{Enter}');
  await userEvent.keyboard('{Enter}');
  expect(requests).toHaveLength(1);

  answer();
  await expect.element(page.getByRole('button', { name: 'Create' })).not.toHaveAttribute('data-pending');
  await userEvent.keyboard('{Enter}');

  await expect.poll(() => requests).toHaveLength(2);
});

test('has the user confirm it is them before it is sent, when it asks them to', async () => {
  const requests = fakeServer();
  fakeEndpoint('/profile/confirmation', ({ method }) =>
    method.toLowerCase() === 'get' ? { data: { confirmed: false, has_passkeys: false } } : { data: {} },
  );
  await renderInApp(
    <Form action="/profile/password" method="put" confirmsIdentity>
      <TextField name="password" label="New password" isRequired />
      <Button type="submit">Change password</Button>
    </Form>,
  );

  await page.getByRole('textbox', { name: 'New password' }).fill('correct horse battery');
  await page.getByRole('button', { name: 'Change password' }).click();

  const dialog = page.getByRole('dialog', { name: "Confirm it's you" });
  await dialog.getByLabelText('Current password').fill('secret');
  expect(requests).toHaveLength(0);

  await dialog.getByRole('button', { name: 'Confirm' }).click();

  await expect
    .poll(() => requests)
    .toMatchObject([{ url: '/profile/password', data: { password: 'correct horse battery' } }]);
});

test('is sent once, however many times it is submitted while the server is asked who it is', async () => {
  const requests = fakeServer();
  const { promise, resolve } = Promise.withResolvers<void>();
  const confirmations = fakeEndpoint('/profile/confirmation', async () => {
    await promise;

    return { data: { confirmed: true, has_passkeys: false } };
  });
  await renderInApp(
    <Form action="/profile/password" method="put" confirmsIdentity>
      <TextField name="password" label="New password" isRequired />
      <Button type="submit">Change password</Button>
    </Form>,
  );

  await page.getByRole('textbox', { name: 'New password' }).fill('correct horse battery');
  await userEvent.keyboard('{Enter}');
  await userEvent.keyboard('{Enter}');
  await expect.poll(() => confirmations).toHaveLength(1);
  resolve();

  await expect.poll(() => requests).toHaveLength(1);
  expect(confirmations).toHaveLength(1);
});

test('says so when the server fails to tell whether the user confirmed it is them', async () => {
  const requests = fakeServer();
  fakeEndpoint('/profile/confirmation', () => ({ status: 500, data: {} }));
  await renderInApp(
    <Form action="/profile/password" method="put" confirmsIdentity>
      <Button type="submit">Change password</Button>
    </Form>,
  );

  await page.getByRole('button', { name: 'Change password' }).click();

  await expect.element(page.getByRole('alert')).toHaveTextContent("We couldn't check that it's you. Try again.");
  expect(requests).toHaveLength(0);
});
