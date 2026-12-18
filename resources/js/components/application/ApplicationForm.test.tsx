import { beforeEach, expect, test } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { fakeEndpoint, fakeServer, renderInApp } from '../../testing/app';
import type { ChoiceOption, SchemaNode } from '../schema/types';
import type { SentAnswers } from './answers';
import { ApplicationForm } from './ApplicationForm';
import { forgetForms } from './formState';

function node(id: string, type: SchemaNode['type'], extra: Partial<SchemaNode> = {}): SchemaNode {
  return { id, type, label: id, description: null, audience: 'everyone', edits: 0, children: [], ...extra };
}

const options = (...labels: string[]): ChoiceOption[] =>
  labels.map((label) => ({ id: label.toLowerCase(), label, value: null }));

const pages = [
  node('page', 'page', {
    label: 'About you',
    children: [
      node('name', 'text', { label: 'Name', required: true }),
      node('member', 'boolean', { label: 'Already a member' }),
      node('number', 'text', { label: 'Member number', condition: ['=', 'node:member', true] }),
      node('colour', 'choice', {
        label: 'Colour',
        options: { source: 'inline', items: options('Red', 'Blue') },
      }),
      node('country', 'choice', {
        label: 'Country',
        options: { source: 'inline', items: options('France', 'Belgium', 'Canada', 'Chile') },
      }),
      node('story', 'text_long', { label: 'Story', max_length: 10 }),
      node('born', 'date', { label: 'Born' }),
      node('children', 'repetition', {
        label: 'Children',
        children: [node('child', 'text', { label: 'First name' })],
      }),
    ],
  }),
];

/** The application of the test: the form of each is kept apart from the others. */
let app = '';

beforeEach(() => {
  forgetForms();
  app = crypto.randomUUID();
  history.replaceState(history.state, '', location.pathname);
});

const empty: SentAnswers = { sequence: 3, values: {}, rows: {} };

function Form({ answers = empty, maxRows = 100 }: { answers?: SentAnswers; maxRows?: number }) {
  return (
    <ApplicationForm application={app} nodes={pages} answers={answers} listed={{}} fewOptions={3} maxRows={maxRows} />
  );
}

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

test('saves what is typed once the typing stops, and what is picked at once', async () => {
  const requests = fakeServer();
  await renderInApp(<Form />);

  await page.getByRole('textbox', { name: 'Name' }).click();
  await userEvent.keyboard('Ada');
  expect(requests).toEqual([]);
  await expect.poll(() => requests).toHaveLength(1);
  expect(requests[0]).toEqual({
    method: 'put',
    url: `/applications/${app}/answers/name`,
    data: { sequence: 3, value: 'Ada' },
  });

  await page.getByRole('radio', { name: 'Blue' }).click({ force: true });
  await expect.poll(() => requests.at(-1)?.data).toEqual({ sequence: 3, value: 'blue' });
  await expect.element(page.getByText('All answers saved')).toBeVisible();
  // Saved after each pause in typing, the answers aren't announced to be.
  await expect.element(page.getByRole('status')).toBeEmptyDOMElement();

  // What is picked doesn't wait for what is still being typed, which is saved as it is once the field is left.
  await page.getByRole('textbox', { name: 'Name' }).click();
  await userEvent.keyboard(' King');
  await page.getByText('Red', { exact: true }).click();
  await expect
    .poll(() => requests.map(({ data }) => (data as { value: unknown }).value), { timeout: 400 })
    .toEqual(['Ada', 'blue', 'red', 'Ada King']);
});

test('shows a choice of many options as a list to search', async () => {
  fakeServer();
  await renderInApp(<Form />);

  await expect.element(page.getByRole('radio', { name: 'France' })).not.toBeInTheDocument();
  await page.getByRole('button', { name: /Country/ }).click();
  await userEvent.keyboard('bel');
  await expect.element(page.getByRole('option', { name: 'Belgium' })).toBeVisible();
  await expect.element(page.getByRole('option', { name: 'France' })).not.toBeInTheDocument();
});

test('shows the fields that the answers call for, as they are given', async () => {
  const requests = fakeServer();
  await renderInApp(<Form />);

  await expect.element(page.getByRole('textbox', { name: 'Member number (optional)' })).not.toBeInTheDocument();
  await page.getByRole('switch', { name: 'Already a member' }).click({ force: true });
  await expect.element(page.getByRole('textbox', { name: 'Member number (optional)' })).toBeVisible();
  await expect.poll(() => requests.at(-1)?.data).toEqual({ sequence: 3, value: true });
});

test('adds a row, and saves its fields by the lid it made for it', async () => {
  const requests = fakeServer();
  await renderInApp(<Form />);

  await page.getByRole('button', { name: 'Add an entry' }).click();
  await page.getByRole('textbox', { name: 'First name (optional)' }).fill('Byron');
  await page.getByRole('textbox', { name: 'Name' }).click();
  await expect.poll(() => requests).toHaveLength(2);

  const [added, written] = requests;
  const { lid, position } = added.data as { lid: string; position: string };
  expect(added).toMatchObject({ method: 'post', url: `/applications/${app}/rows`, data: { repetition: 'children' } });
  expect(position).toMatch(/^[0-9A-Za-z]+$/);
  expect(written).toEqual({
    method: 'put',
    url: `/applications/${app}/answers/child:${lid}`,
    data: { sequence: 3, value: 'Byron' },
  });
});

test('moves and removes the rows it was sent, by their ids', async () => {
  const requests = fakeServer();
  const answers: SentAnswers = {
    sequence: 3,
    values: { 'child:rbbb': { type: 'text', value: 'Ada' }, 'child:rccc': { type: 'text', value: 'Byron' } },
    rows: {
      children: [
        { id: 'rbbb', position: 'a0' },
        { id: 'rccc', position: 'a1' },
      ],
    },
  };
  await renderInApp(<Form answers={answers} />);

  await page.getByRole('button', { name: 'Move up' }).nth(1).click();
  await expect.element(page.getByRole('textbox', { name: 'First name (optional)' }).first()).toHaveValue('Byron');
  await page.getByRole('button', { name: 'Remove' }).nth(1).click();
  await expect.element(page.getByRole('textbox', { name: 'First name (optional)' })).toHaveValue('Byron');

  await expect
    .poll(() => requests.map(({ url, data }) => [url, data]))
    .toEqual([
      [`/applications/${app}/rows/rccc`, { position: expect.stringMatching(/^[0-9A-Za-z]+$/), sequence: 3 }],
      [`/applications/${app}/rows/rbbb`, { deleted: true, sequence: 3 }],
    ]);
  const [[, moved]] = requests.map(({ url, data }) => [url, data] as const);
  expect((moved as { position: string }).position < 'a0').toBe(true);
});

test('adds no more rows than a repetition holds', async () => {
  fakeServer();
  await renderInApp(<Form maxRows={2} />);
  const add = page.getByRole('button', { name: 'Add an entry' });

  await add.click();
  await add.click();
  await expect.element(add).toBeDisabled();
  await expect.element(page.getByText('No more than 2 entries can be added.')).toBeVisible();

  await page.getByRole('button', { name: 'Remove' }).first().click();
  await expect.element(add).toBeEnabled();
});

test('tells by a field why the server refused its answer', async () => {
  fakeServer();
  fakeEndpoint(`/applications/${app}/answers/story`, () => ({
    status: 422,
    data: { message: 'Too long.', errors: { value: ['The answer can be 10 characters long.'] } },
  }));
  await renderInApp(<Form />);

  const story = page.getByRole('textbox', { name: 'Story (optional)' });
  await story.click();
  await userEvent.keyboard('Once upon a time');
  await expect.element(page.getByText('16 / 10')).toBeVisible();
  await pause(600);

  await expect.element(story).toHaveAccessibleDescription(/The answer can be 10 characters long\./);
});

test('goes on with the other answers when the server fails one', async () => {
  const requests = fakeServer();
  fakeEndpoint(`/applications/${app}/answers/story`, () => ({ status: 500, data: '' }));
  await renderInApp(<Form />);

  const story = page.getByRole('textbox', { name: 'Story (optional)' });
  await story.click();
  await userEvent.keyboard('Once');
  await page.getByRole('radio', { name: 'Blue' }).click({ force: true });

  await expect.element(story).toHaveAccessibleDescription(/This answer couldn't be saved\./);
  await expect.poll(() => requests.at(-1)?.data).toEqual({ sequence: 3, value: 'blue' });
  await expect.element(page.getByText('All answers saved')).toBeVisible();
});

test('takes back a row the server refused, with what was typed in it', async () => {
  const requests = fakeServer();
  fakeEndpoint(`/applications/${app}/rows`, async () => {
    await pause(300);

    return {
      status: 422,
      data: { message: 'Invalid.', errors: { repetition: ['A repetition holds 2 rows at most.'] } },
    };
  });
  await renderInApp(<Form />);

  await page.getByRole('button', { name: 'Add an entry' }).click();
  await page.getByRole('textbox', { name: 'First name (optional)' }).fill('Byron');
  await page.getByRole('textbox', { name: 'Name' }).click();

  await expect.element(page.getByRole('alert')).toHaveTextContent('A repetition holds 2 rows at most.');
  await expect.element(page.getByRole('textbox', { name: 'First name (optional)' })).not.toBeInTheDocument();
  await expect.element(page.getByText('All answers saved')).toBeVisible();
  expect(requests).toEqual([]);
});

test('keeps the answers given once the session ended, which can still be changed', async () => {
  fakeServer();
  fakeEndpoint(`/applications/${app}/answers/member`, () => ({ status: 401, data: { message: 'Unauthenticated.' } }));
  await renderInApp(<Form />);

  await page.getByRole('switch', { name: 'Already a member' }).click({ force: true });

  await expect
    .element(page.getByRole('status'))
    .toHaveTextContent('Your session has ended. Sign in again and come back to this form to save your latest answers.');
  await expect.element(page.getByRole('textbox', { name: 'Name' })).not.toHaveAttribute('readonly');
});

test('warns before the tab is closed on answers that are still on their way, once the form is left', async () => {
  fakeServer();
  const { promise: held, resolve: release } = Promise.withResolvers<void>();
  fakeEndpoint(`/applications/${app}/answers/member`, async () => (await held, { status: 204, data: null }));
  const { unmount } = await renderInApp(<Form />);

  await page.getByRole('switch', { name: 'Already a member' }).click({ force: true });
  await unmount();

  const closing = new Event('beforeunload', { cancelable: true });
  window.dispatchEvent(closing);
  expect(closing.defaultPrevented).toBe(true);

  release();
  await pause(50);
  const closingOnceSaved = new Event('beforeunload', { cancelable: true });
  window.dispatchEvent(closingOnceSaved);
  expect(closingOnceSaved.defaultPrevented).toBe(false);
});

test('puts back the row last removed, with what it held', async () => {
  const requests = fakeServer();
  const answers: SentAnswers = {
    sequence: 3,
    values: { 'child:rbbb': { type: 'text', value: 'Ada' }, 'child:rccc': { type: 'text', value: 'Byron' } },
    rows: {
      children: [
        { id: 'rbbb', position: 'a0' },
        { id: 'rccc', position: 'a1' },
      ],
    },
  };
  await renderInApp(<Form answers={answers} />);

  await page.getByRole('button', { name: 'Remove' }).first().click();
  await expect.element(page.getByRole('button', { name: 'Undo' })).toHaveFocus();
  await expect.element(page.getByRole('button', { name: 'Undo' })).toHaveAccessibleDescription('Entry 1 removed.');
  await page.getByRole('button', { name: 'Undo' }).click();

  await expect.element(page.getByRole('textbox', { name: 'First name (optional)' }).first()).toHaveValue('Ada');
  await expect.element(page.getByRole('button', { name: 'Undo' })).not.toBeInTheDocument();
  await expect
    .poll(() => requests.map(({ url, data }) => [url, data]))
    .toEqual([
      [`/applications/${app}/rows/rbbb`, { deleted: true, sequence: 3 }],
      [`/applications/${app}/rows/rbbb`, { deleted: false, sequence: 3 }],
    ]);
});

test('saves a date typed in once the typing stops, and not each date on the way', async () => {
  const requests = fakeServer();
  const answers: SentAnswers = { sequence: 3, values: { born: { type: 'date', value: '2020-05-10' } }, rows: {} };
  await renderInApp(<Form answers={answers} />);

  await page.getByRole('spinbutton', { name: /year/i }).click();
  await userEvent.keyboard('1999');

  await expect.poll(() => requests).toHaveLength(1);
  await pause(600);
  expect(requests.map(({ data }) => data)).toEqual([{ sequence: 3, value: '1999-05-10' }]);
});
