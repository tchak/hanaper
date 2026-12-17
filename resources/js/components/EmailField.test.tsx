import { expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { fakeChecks, fakeServer, renderInApp } from '../testing/app';
import { Button } from './Button';
import { EmailField } from './EmailField';
import { Form } from './Form';

const taken = 'The email has already been taken.';
const field = page.getByRole('textbox', { name: 'Email' });

function AddEmail() {
  return (
    <Form action="/emails" method="post" resetOnSuccess>
      <EmailField label="Email" />
      <Button type="submit">Add</Button>
    </Form>
  );
}

test('has an address checked once it looks like a whole one', async () => {
  const checked = fakeChecks(() => ({ email: taken }));
  await renderInApp(<AddEmail />);

  await field.click();
  await userEvent.keyboard('ada@example');
  await new Promise((resolve) => setTimeout(resolve, 500));
  expect(checked).toEqual([]);

  await userEvent.keyboard('.com');
  await expect.element(field).toHaveAccessibleDescription(taken);
  expect(checked).toEqual([{ email: 'ada@example.com' }]);
});

test('is emptied by the form it was sent with, and has nothing against it then', async () => {
  const checked = fakeChecks(() => ({ email: taken }));
  const requests = fakeServer();
  await renderInApp(<AddEmail />);

  await field.fill('ada@example.com');
  await page.getByRole('button', { name: 'Add' }).click();
  await expect.element(field).toHaveValue('');
  await new Promise((resolve) => setTimeout(resolve, 500));

  expect(requests).toHaveLength(1);
  expect(checked).toEqual([]);
  await expect.element(page.getByText(taken)).not.toBeInTheDocument();
});
