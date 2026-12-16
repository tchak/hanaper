import { expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp, slowServer } from '../testing/app';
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
