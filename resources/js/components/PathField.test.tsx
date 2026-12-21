import { useState } from 'react';
import { expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { fakeChecks, fakeServer, renderInApp, slowServer } from '../testing/app';
import { Button } from './Button';
import { Form } from './Form';
import { PathField } from './PathField';

const taken = 'This path is already taken.';

function AddPath({ current = '' }: { current?: string }) {
  const [path, setPath] = useState(current);

  return (
    <Form action="/paths" method="post">
      {({ processing }) => (
        <>
          <PathField value={path} onChange={setPath} />
          <Button type="submit" isPending={processing}>
            Add
          </Button>
        </>
      )}
    </Form>
  );
}

const field = page.getByRole('textbox', { name: 'Path' });
const add = page.getByRole('button', { name: 'Add' });

test('says whether the path can be taken once the user stops typing', async () => {
  const checked = fakeChecks(({ path }) => (path === 'grant' ? { path: taken } : {}));
  await renderInApp(<AddPath />);

  await field.click();
  await userEvent.keyboard('grant');
  await expect.element(field).toHaveAccessibleDescription(expect.stringContaining(taken));
  expect(checked).toEqual([{ path: 'grant' }]);

  // Leaving the field takes nothing away from what is wrong with it.
  await userEvent.tab();
  await expect.element(field).toHaveAccessibleDescription(expect.stringContaining(taken));

  await field.fill('grants');
  await expect.element(page.getByText(taken)).not.toBeInTheDocument();
  await expect.element(field).toHaveAccessibleDescription(expect.stringContaining('/start/grants'));

  await field.fill('grant');
  await expect.element(field).toHaveAccessibleDescription(expect.stringContaining(taken));
});

test('leaves the path the form came with alone', async () => {
  const checked = fakeChecks(() => ({ path: taken }));
  await renderInApp(<AddPath current="grant" />);

  await field.click();
  await userEvent.tab();
  await new Promise((resolve) => setTimeout(resolve, 500));

  expect(checked).toEqual([]);
});

test('keeps what the server refused when the form was sent, which a check may know nothing of', async () => {
  const tooMany = 'A repository has only so many paths.';
  const checked = fakeChecks(() => ({}));
  fakeServer({ path: tooMany });
  await renderInApp(<AddPath />);

  await field.fill('grant');
  await add.click();
  await expect.element(field).toHaveAccessibleDescription(expect.stringContaining(tooMany));
  await new Promise((resolve) => setTimeout(resolve, 500));

  await expect.element(field).toHaveAccessibleDescription(expect.stringContaining(tooMany));
  expect(checked).toEqual([]);
});

test('forgets a check that is still on its way when the form is sent', async () => {
  const { promise, resolve } = Promise.withResolvers<{ path: string }>();
  const checked = fakeChecks(() => promise);
  const { requests, answer } = slowServer();
  await renderInApp(<AddPath />);

  await field.fill('grant');
  await expect.poll(() => checked).toHaveLength(1);
  await add.click();
  await expect.poll(() => requests).toHaveLength(1);

  answer();
  await expect.element(add).not.toHaveAttribute('data-pending');

  // It comes after the form itself took the path.
  resolve({ path: taken });
  await new Promise((done) => setTimeout(done, 500));

  await expect.element(page.getByText(taken)).not.toBeInTheDocument();
});

test('checks a path that was typed while another was sent', async () => {
  const checked = fakeChecks(() => ({}));
  const { requests, answer } = slowServer({ name: 'The name is taken.' });
  await renderInApp(<AddPath />);

  await field.fill('grant');
  await add.click();
  await expect.poll(() => requests).toHaveLength(1);
  await field.fill('grants');
  answer();

  await expect.poll(() => checked).toEqual([{ path: 'grants' }]);
});
