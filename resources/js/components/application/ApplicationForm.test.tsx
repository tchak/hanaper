import { beforeEach, expect, onTestFinished, test, vi } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { fakeEndpoint, fakeServer, renderInApp } from '../../testing/app';
import type { ChoiceOption, SchemaNode } from '../schema/types';
import type { SentAnswers } from './answers';
import { ApplicationForm } from './ApplicationForm';
import { forgetForms } from './formState';
import type { Submission } from './ReviewStep';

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

const empty: SentAnswers = { read_at: 3, sequence: 3, values: {}, rows: {} };

const submittable = {
  hasDefaultTeam: true,
  acceptsSubmissions: true,
  hasConfirmedEmail: true,
  allowsCorrections: true,
};

function Form({
  answers = empty,
  maxRows = 100,
  nodes = pages,
  submission = submittable,
  listed = {},
}: {
  answers?: SentAnswers;
  maxRows?: number;
  nodes?: SchemaNode[];
  submission?: Submission;
  listed?: Record<string, ChoiceOption[]>;
}) {
  return (
    <ApplicationForm
      path={`/applications/${app}`}
      action={`/applications/${app}/submission`}
      nodes={nodes}
      answers={answers}
      listed={listed}
      fewOptions={3}
      maxRows={maxRows}
      submission={submission}
    />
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

test('searches the options again once the connection is back', async () => {
  fakeServer();
  const answers = [
    () => Promise.reject(new TypeError('Failed to fetch')),
    async () => Response.json({ options: options('Lyon') }),
  ];
  const spy = vi.spyOn(window, 'fetch').mockImplementation(() => (answers.shift() ?? answers[0])());
  onTestFinished(() => spy.mockRestore());
  const town = node('town', 'choice', { label: 'Town', options: { source: 'set', id: 'towns' } as never });
  await renderInApp(<Form nodes={[node('page', 'page', { children: [town] })]} />);
  await expect.poll(() => spy.mock.calls).toHaveLength(1);
  await pause(50);

  window.dispatchEvent(new Event('online'));
  await expect.poll(() => spy.mock.calls).toHaveLength(2);
  await page.getByRole('button', { name: /Town/ }).click();

  await expect.element(page.getByRole('option', { name: 'Lyon' })).toBeVisible();
});

test('looks up the options of a choice once for all the entries that ask for it', async () => {
  fakeServer();
  const spy = vi.spyOn(window, 'fetch').mockImplementation(async () => {
    // Long enough for every entry to have asked.
    await pause(200);

    return Response.json({ options: options('Lyon') });
  });
  onTestFinished(() => spy.mockRestore());
  const town = node('town', 'choice', { label: 'Town', options: { source: 'set', id: 'towns' } as never });
  const nodes = [node('page', 'page', { children: [node('homes', 'repetition', { children: [town] })] })];
  const rows = ['rbbb', 'rccc', 'rddd'].map((id, index) => ({ id, position: `a${index}` }));
  await renderInApp(<Form nodes={nodes} answers={{ ...empty, rows: { homes: rows } }} />);

  await page.getByRole('button', { name: /Town/ }).last().click();
  await expect.element(page.getByRole('option', { name: 'Lyon' })).toBeVisible();
  await userEvent.keyboard('{Escape}');
  await page.getByRole('button', { name: /Town/ }).first().click();
  await expect.element(page.getByRole('option', { name: 'Lyon' })).toBeVisible();

  expect(spy).toHaveBeenCalledOnce();
});

test('shows an option that was picked and is no longer offered, until another is', async () => {
  const requests = fakeServer();
  const [green, red] = options('Green', 'Red');
  const colours = node('colours', 'choice_list', {
    label: 'Colours',
    options: { source: 'inline', items: options('Red', 'Blue') },
  });
  const [form] = pages;
  await renderInApp(
    <Form
      nodes={[{ ...form, children: [...form.children, colours] }]}
      answers={{
        ...empty,
        values: { colour: { type: 'choice', value: green }, colours: { type: 'choice_list', value: [green, red] } },
      }}
    />,
  );
  const radio = page.getByRole('radio', { name: 'Green (no longer offered)' });
  const checkbox = page.getByRole('checkbox', { name: 'Green (no longer offered)' });

  await expect.element(radio).toBeChecked();
  await expect.element(checkbox).toBeChecked();
  await page.getByRole('radio', { name: 'Blue' }).click({ force: true });
  await page.getByRole('checkbox', { name: 'Blue' }).click({ force: true });

  await expect.element(radio).not.toBeInTheDocument();
  await expect.element(checkbox).not.toBeInTheDocument();
  await expect
    .poll(() => requests.map(({ data }) => (data as { value: unknown }).value))
    .toEqual(['blue', ['red', 'blue']]);
});

test('picks none of the options of an earlier search', async () => {
  const requests = fakeServer();
  const spy = vi.spyOn(window, 'fetch').mockImplementation(async (url) => {
    const search = new URL(url as string, location.href).searchParams.get('search') ?? '';
    await pause(search === '' ? 200 : 0);

    return Response.json({ options: options('Ain', 'Ardèche', 'Lyon').filter(({ id }) => id.includes(search)) });
  });
  onTestFinished(() => spy.mockRestore());
  const town = node('town', 'choice', { label: 'Town', options: { source: 'set', id: 'towns' } as never });
  await renderInApp(<Form nodes={[node('page', 'page', { children: [town] })]} />);

  // It opens before there is anything to pick from.
  await page.getByRole('button', { name: /Town/ }).click();
  await expect.element(page.getByRole('searchbox')).toHaveFocus();
  await expect.element(page.getByText('No option found.')).not.toBeInTheDocument();
  await expect.element(page.getByRole('option', { name: 'Ain' })).toBeVisible();
  await userEvent.keyboard('{ArrowDown}ly{Enter}');
  await expect.element(page.getByRole('option', { name: 'Ain' })).not.toBeInTheDocument();
  expect(requests).toEqual([]);

  await userEvent.keyboard('{ArrowDown}{Enter}');
  await expect.poll(() => requests.map(({ data }) => data)).toEqual([{ sequence: 3, value: 'lyon' }]);
});

test('shows the fields that the answers call for, as they are given', async () => {
  const requests = fakeServer();
  await renderInApp(<Form />);

  await expect.element(page.getByRole('textbox', { name: 'Member number (optional)' })).not.toBeInTheDocument();
  await page.getByRole('switch', { name: 'Already a member' }).click({ force: true });
  await expect.element(page.getByRole('textbox', { name: 'Member number (optional)' })).toBeVisible();
  await expect.poll(() => requests.at(-1)?.data).toEqual({ sequence: 3, value: true });
});

test('groups the fields of a field set under its title', async () => {
  const requests = fakeServer();
  const address = node('address', 'field_set', {
    label: 'Address',
    description: 'Where you live.',
    children: [node('city', 'text', { label: 'City', required: true })],
  });
  await renderInApp(<Form nodes={[node('page', 'page', { children: [address] })]} />);
  const group = page.getByRole('group', { name: 'Address' });

  await expect.element(group).toHaveAccessibleDescription('Where you live.');
  await group.getByRole('textbox', { name: 'City' }).fill('Paris');
  await expect.poll(() => requests.at(-1)?.url).toBe(`/applications/${app}/answers/city`);
});

test('numbers the sections it shows, again as the answers call for more', async () => {
  fakeServer();
  const nodes = [
    node('page', 'page', {
      children: [
        node('member', 'boolean', { label: 'Already a member' }),
        node('membership', 'section', { label: 'Membership', condition: ['=', 'node:member', true] }),
        node('project', 'section', { label: 'Project' }),
      ],
    }),
  ];
  await renderInApp(<Form nodes={nodes} />);

  await expect.element(page.getByRole('heading', { name: '1. Project', exact: true })).toBeVisible();
  await page.getByRole('switch', { name: 'Already a member' }).click({ force: true });
  await expect.element(page.getByRole('heading', { name: '1. Membership', exact: true })).toBeVisible();
  await expect.element(page.getByRole('heading', { name: '2. Project', exact: true })).toBeVisible();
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
    read_at: 3,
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
  await expect.element(story).toHaveAccessibleDescription('10 characters at most.');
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
  await expect.element(page.getByRole('status')).toHaveTextContent("Some of your answers couldn't be saved.");
  await expect.element(page.getByText('All answers saved')).not.toBeInTheDocument();
});

test('tells by a switch why the server refused it', async () => {
  fakeServer();
  fakeEndpoint(`/applications/${app}/answers/member`, () => ({ status: 500, data: '' }));
  await renderInApp(<Form />);

  const member = page.getByRole('switch', { name: 'Already a member' });
  await member.click({ force: true });

  await expect.element(member).toHaveAccessibleDescription(/This answer couldn't be saved\./);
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

test('leaves a number alone when the page is scrolled over it, and warns before the tab is closed on one being typed', async () => {
  const requests = fakeServer();
  const age = node('age', 'integer', { label: 'Age' });
  await renderInApp(<Form nodes={[node('page', 'page', { children: [age] })]} />);

  const field = page.getByRole('textbox', { name: 'Age (optional)' });
  await field.click();
  await userEvent.keyboard('36');
  field.element().dispatchEvent(new WheelEvent('wheel', { deltaY: 10, bubbles: true, cancelable: true }));
  await expect.element(field).toHaveValue('36');
  expect(requests).toEqual([]);

  const closing = new Event('beforeunload', { cancelable: true });
  window.dispatchEvent(closing);

  expect(closing.defaultPrevented).toBe(true);
  await expect.poll(() => requests.map(({ data }) => data)).toEqual([{ sequence: 3, value: 36 }]);
});

test('puts back the row last removed, with what it held', async () => {
  const requests = fakeServer();
  const answers: SentAnswers = {
    read_at: 3,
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
  await userEvent.keyboard('{Enter}');

  await expect.element(page.getByRole('group', { name: 'Entry 1 of 2' })).toHaveFocus();
  await expect.element(page.getByRole('textbox', { name: 'First name (optional)' }).first()).toHaveValue('Ada');
  await expect.element(page.getByRole('button', { name: 'Undo' })).not.toBeInTheDocument();
  await expect
    .poll(() => requests.map(({ url, data }) => [url, data]))
    .toEqual([
      [`/applications/${app}/rows/rbbb`, { deleted: true, sequence: 3 }],
      [`/applications/${app}/rows/rbbb`, { deleted: false, sequence: 3 }],
    ]);
});

test('gives the focus to the button that puts back each entry that is removed', async () => {
  fakeServer();
  const rows = ['rbbb', 'rccc'].map((id, index) => ({ id, position: `a${index}` }));
  await renderInApp(<Form answers={{ ...empty, rows: { children: rows } }} />);
  const undo = page.getByRole('button', { name: 'Undo' });

  await page.getByRole('button', { name: 'Remove' }).first().click();
  await expect.element(undo).toHaveFocus();
  await page.getByRole('button', { name: 'Remove' }).click();

  await expect.element(page.getByText('No entries yet.')).toBeVisible();
  await expect.element(undo).toHaveFocus();
});

test('saves a date typed in once the typing stops, and not each date on the way', async () => {
  const requests = fakeServer();
  const answers: SentAnswers = {
    read_at: 3,
    sequence: 3,
    values: { born: { type: 'date', value: '2020-05-10' } },
    rows: {},
  };
  await renderInApp(<Form answers={answers} />);

  await page.getByRole('spinbutton', { name: /year/i }).click();
  await userEvent.keyboard('1999');

  await expect.poll(() => requests).toHaveLength(1);
  await pause(600);
  expect(requests.map(({ data }) => data)).toEqual([{ sequence: 3, value: '1999-05-10' }]);
});

/** A form of a single page, which asks for a name and for the first name of each child. */
const short = [
  node('about', 'page', {
    label: 'About you',
    children: [
      node('name', 'text', { label: 'Name', required: true }),
      node('story', 'text_long', { label: 'Story', max_length: 10 }),
      node('children', 'repetition', {
        label: 'Children',
        children: [node('child', 'text', { label: 'First name', required: true })],
      }),
    ],
  }),
];

const review = () => history.replaceState(history.state, '', `${location.pathname}?page=review-and-submit`);

test('lists what the pages lack, and offers to submit only once they lack nothing', async () => {
  fakeServer();
  review();
  const answers: SentAnswers = {
    ...empty,
    rows: {
      children: [
        { id: 'rbbb', position: 'a0' },
        { id: 'rccc', position: 'a1' },
      ],
    },
  };
  await renderInApp(<Form nodes={short} answers={answers} />);

  const lacks = page.getByRole('heading', { name: 'Some pages are not complete' });
  await expect.element(lacks).toBeVisible();
  await expect
    .element(page.getByRole('link', { name: 'About you' }))
    .toHaveAttribute('href', expect.stringMatching(/\?page=about$/));
  await expect.element(page.getByText('Name: has to be answered', { exact: true })).toBeVisible();
  await expect.element(page.getByText('First name: has to be answered, in 2 entries')).toBeVisible();
  await expect.element(page.getByRole('button', { name: 'Submit' })).toBeDisabled();
  await expect
    .element(page.getByText("Once submitted, an application can't go back to being a draft."))
    .not.toBeInTheDocument();
});

test('tells the bounds that the answers are out of', async () => {
  fakeServer();
  review();
  const bounded = node('page', 'page', {
    children: [
      node('height', 'integer', { label: 'Height', unit: 'cm', max: 250 }),
      node('born', 'date', { label: 'Born', min: '1900-01-01' }),
      node('story', 'text', { label: 'Story', max_length: 3 }),
    ],
  });
  const answers: SentAnswers = {
    ...empty,
    values: {
      height: { type: 'integer', value: 300 },
      born: { type: 'date', value: '1899-12-31' },
      story: { type: 'text', value: 'Once' },
    },
  };
  await renderInApp(<Form nodes={[bounded]} answers={answers} />);

  await expect.element(page.getByText(/^Height: can't be more than 250\scm$/)).toBeVisible();
  await expect.element(page.getByText("Born: can't be before 1 Jan 1900")).toBeVisible();
  await expect.element(page.getByText("Story: can't be more than 3 characters long")).toBeVisible();
});

test('submits once every answer is saved', async () => {
  const requests = fakeServer();
  await renderInApp(<Form nodes={short} />);

  await page.getByRole('textbox', { name: 'Name' }).click();
  await userEvent.keyboard('Ada');
  // Going to the step leaves the field, whose answer is sent.
  await page.getByRole('button', { name: 'Next' }).click();
  await expect.element(page.getByRole('heading', { name: 'Some pages are not complete' })).not.toBeInTheDocument();
  await expect
    .element(page.getByRole('note'))
    .toHaveTextContent("Once submitted, an application can't go back to being a draft.");
  await expect.element(page.getByRole('definition').first()).toHaveTextContent('Ada');

  await page.getByRole('button', { name: 'Submit' }).click();

  await expect
    .poll(() => requests.map(({ method, url, data }) => [method, url, data]))
    .toEqual([
      ['put', `/applications/${app}/answers/name`, { sequence: 3, value: 'Ada' }],
      ['post', `/applications/${app}/submission`, {}],
    ]);
});

test('no longer submits, once its answers are saved, a form that its applicant went back to', async () => {
  const requests = fakeServer();
  const { promise: held, resolve: release } = Promise.withResolvers<void>();
  fakeEndpoint(`/applications/${app}/answers/name`, async () => (await held, { status: 204, data: null }));
  await renderInApp(<Form nodes={short} />);

  await page.getByRole('textbox', { name: 'Name' }).fill('Ada');
  await page.getByRole('button', { name: 'Next' }).click();
  await page.getByRole('button', { name: 'Submit' }).click();
  await page.getByRole('button', { name: 'Previous' }).click();
  await expect.element(page.getByRole('textbox', { name: 'Name' })).toBeVisible();
  release();
  await expect.element(page.getByText('All answers saved')).toBeVisible();
  await pause(50);

  expect(requests).toEqual([]);
});

test('submits once a choice is saved, which filled in another field meanwhile', async () => {
  const requests = fakeServer();
  const { promise: held, resolve: release } = Promise.withResolvers<void>();
  const story = { type: 'text', value: 'As red' };
  fakeEndpoint(`/applications/${app}/answers/colour`, async () => {
    await held;

    return { data: { filled: { story: { value: story, filled: story, in_conflict: false } } } };
  });
  const colour = node('colour', 'choice', { label: 'Colour', options: { source: 'inline', items: options('Red') } });
  const nodes = [node('about', 'page', { children: [colour, node('story', 'text_long', { label: 'Story' })] })];
  await renderInApp(<Form nodes={nodes} />);

  await page.getByRole('radio', { name: 'Red' }).click({ force: true });
  await page.getByRole('button', { name: 'Next' }).click();
  await page.getByRole('button', { name: 'Submit' }).click();
  release();

  await expect.poll(() => requests.map(({ url }) => url)).toEqual([`/applications/${app}/submission`]);
});

test('submits nothing on the click that goes to the review step, which brings the button that submits', async () => {
  const requests = fakeServer();
  await renderInApp(<Form nodes={short} answers={{ ...empty, values: { name: { type: 'text', value: 'Ada' } } }} />);

  await page.getByRole('button', { name: 'Next' }).click();
  await expect.element(page.getByRole('button', { name: 'Submit' })).toBeEnabled();
  await pause(100);

  expect(requests).toEqual([]);
});

test("doesn't offer to submit while the server refuses one of the answers", async () => {
  fakeServer();
  fakeEndpoint(`/applications/${app}/answers/story`, () => ({
    status: 422,
    data: { message: 'Too long.', errors: { value: ['The answer can be 10 characters long.'] } },
  }));
  await renderInApp(<Form nodes={short} answers={{ ...empty, values: { name: { type: 'text', value: 'Ada' } } }} />);

  const story = page.getByRole('textbox', { name: 'Story (optional)' });
  await story.click();
  await userEvent.keyboard('Once upon a time');
  await userEvent.tab();
  await expect.element(story).toHaveAccessibleDescription(/The answer can be 10 characters long\./);
  await page.getByRole('button', { name: 'Next' }).click();

  await expect.element(page.getByText("Story: couldn't be saved")).toBeVisible();
  await expect.element(page.getByRole('button', { name: 'Submit' })).toBeDisabled();
});

const withChild: SentAnswers = {
  ...empty,
  values: { name: { type: 'text', value: 'Ada' }, 'child:rbbb': { type: 'text', value: 'Byron' } },
  rows: { children: [{ id: 'rbbb', position: 'a0' }] },
};

test('submits once an answer that the server refused went with its entry', async () => {
  const requests = fakeServer();
  fakeEndpoint(`/applications/${app}/answers/child:rbbb`, () => ({
    status: 422,
    data: { message: 'Invalid.', errors: { value: ['The answer can be 10 characters long.'] } },
  }));
  await renderInApp(<Form nodes={short} answers={withChild} />);

  const child = page.getByRole('textbox', { name: 'First name' });
  await child.fill('George Gordon');
  await userEvent.tab();
  await expect.element(child).toHaveAccessibleDescription(/The answer can be 10 characters long\./);
  await page.getByRole('button', { name: 'Remove' }).click();
  await page.getByRole('button', { name: 'Next' }).click();
  await page.getByRole('button', { name: 'Submit' }).click();

  await expect.poll(() => requests.at(-1)?.url).toBe(`/applications/${app}/submission`);
});

test("says that an entry couldn't be removed, and offers to submit nothing", async () => {
  fakeServer();
  fakeEndpoint(`/applications/${app}/rows/rbbb`, () => ({ status: 500, data: '' }));
  await renderInApp(<Form nodes={short} answers={withChild} />);

  await page.getByRole('button', { name: 'Remove' }).click();
  await expect.element(page.getByText(/^Your last change to these entries couldn't be saved\./)).toBeVisible();
  await page.getByRole('button', { name: 'Next' }).click();

  await expect.element(page.getByRole('button', { name: 'Submit' })).toBeDisabled();
});

test('puts what the server refused of a submission on its fields, in the rows the rules tell, and marks their pages', async () => {
  fakeServer();
  const answers: SentAnswers = {
    ...empty,
    values: { name: { type: 'text', value: 'Ada' }, 'child:rbbb': { type: 'text', value: 'Byron' } },
    rows: {
      children: [
        { id: 'rbbb', position: 'a0' },
        { id: 'rccc', position: 'a1' },
      ],
    },
  };
  const twoPages = [...short, node('end', 'page', { label: 'Closing' })];
  // The submission that was refused comes back with the refusals, by field.
  await renderInApp(<Form nodes={twoPages} answers={answers} />, {
    errors: { child: 'This field has to be answered.' },
  });

  const [byron, other] = [0, 1].map((index) => page.getByRole('textbox', { name: 'First name' }).nth(index));
  await expect.element(other).toHaveAccessibleDescription(/This field has to be answered\./);
  await expect.element(byron).not.toHaveAccessibleDescription(/This field has to be answered\./);
  await expect.element(page.getByRole('tab', { name: 'About you (has errors)' })).toBeInTheDocument();
});

test('no longer gives the reason of a refusal once the answer it was about has changed', async () => {
  fakeServer();
  const errors = { name: 'This field has to be answered.', story: 'The story is refused.' };
  const { unmount } = await renderInApp(<Form nodes={short} />, { errors });

  const story = page.getByRole('textbox', { name: 'Story (optional)' });
  await story.fill('Far more than ten characters');
  await expect.element(story).not.toHaveAccessibleDescription(/The story is refused\./);
  await expect
    .element(page.getByRole('textbox', { name: 'Name', exact: true }))
    .toHaveAccessibleDescription(/This field has to be answered\./);

  // The form outlives its page, and is shown again at its last step.
  await unmount();
  review();
  await renderInApp(<Form nodes={short} />, { errors });
  await expect.element(page.getByText('Name: This field has to be answered.')).toBeVisible();
  await expect.element(page.getByText("Story: can't be more than 10 characters long")).toBeVisible();
});

test("says why a draft can't be submitted, rather than offering to", async () => {
  fakeServer();
  review();
  await renderInApp(<Form nodes={short} submission={{ ...submittable, hasDefaultTeam: false }} />);

  await expect
    .element(page.getByText("This application can't be submitted yet: the repository has no team to review it."))
    .toBeVisible();
  await expect.element(page.getByRole('button', { name: 'Submit' })).not.toBeInTheDocument();
});

test('asks for the email address to be confirmed before submitting, and looks again when the user comes back', async () => {
  const requests = fakeServer();
  const asked = fakeEndpoint(`/applications/${app}`, () => ({ status: 200, data: null }));
  review();
  await renderInApp(<Form nodes={short} submission={{ ...submittable, hasConfirmedEmail: false }} />);

  await expect.element(page.getByRole('button', { name: 'Submit' })).not.toBeInTheDocument();
  await page.getByRole('button', { name: 'Send a new link' }).click();
  await expect.poll(() => requests.map(({ method, url }) => [method, url])).toEqual([['post', '/verify-email']]);
  expect(asked).toEqual([]);

  window.dispatchEvent(new Event('focus'));
  await expect.poll(() => requests.at(-1)?.method).toBe('get');
  expect(asked).toHaveLength(1);
});

test('loads the page again once a write finds the application submitted meanwhile', async () => {
  const requests = fakeServer();
  fakeEndpoint(`/applications/${app}/answers/member`, () => ({
    status: 409,
    data: { message: 'This application is no longer a draft.' },
  }));
  await renderInApp(<Form />);

  await page.getByRole('switch', { name: 'Already a member' }).click({ force: true });

  await expect.poll(() => requests.map(({ method }) => method)).toEqual(['get']);
});

test('shows what another owner answered since, once the page is shown again', async () => {
  fakeServer();
  const ada: SentAnswers = { ...empty, values: { name: { type: 'text', value: 'Ada' } } };
  const { unmount } = await renderInApp(<Form nodes={short} answers={ada} />);
  await expect.element(page.getByRole('textbox', { name: 'Name' })).toHaveValue('Ada');
  await unmount();

  review();
  await renderInApp(<Form nodes={short} answers={{ ...empty, read_at: empty.read_at + 1 }} />);

  await expect.element(page.getByText('Name: has to be answered', { exact: true })).toBeVisible();
  await expect.element(page.getByRole('button', { name: 'Submit' })).toBeDisabled();
});

test('saves the other answers once a field left the form, and loads the page again', async () => {
  const requests = fakeServer();
  fakeEndpoint(`/applications/${app}/answers/member`, () => ({
    status: 410,
    data: { message: 'The form has no such field.' },
  }));
  await renderInApp(<Form />);

  await page.getByRole('switch', { name: 'Already a member' }).click({ force: true });
  await page.getByRole('radio', { name: 'Blue' }).click({ force: true });

  await expect.poll(() => requests.map(({ method }) => method).sort()).toEqual(['get', 'put']);
  await expect.element(page.getByText('All answers saved')).toBeVisible();
});

test('loads the page again when the user comes back to it, once they are signed in again', async () => {
  const requests = fakeServer();
  let status = 401;
  const asked = fakeEndpoint(`/applications/${app}`, () => ({ status, data: null }));
  fakeEndpoint(`/applications/${app}/answers/member`, () => ({ status: 401, data: { message: 'Unauthenticated.' } }));
  await renderInApp(<Form />);

  window.dispatchEvent(new Event('focus'));
  await page.getByRole('switch', { name: 'Already a member' }).click({ force: true });
  await expect.element(page.getByText(/^Your session has ended\./)).toBeVisible();
  // Nothing was asked while the answers were saved.
  expect(asked).toEqual([]);

  window.dispatchEvent(new Event('focus'));
  await expect.poll(() => asked).toHaveLength(1);
  await pause(50);
  expect(requests).toEqual([]);

  status = 200;
  window.dispatchEvent(new Event('focus'));
  await expect.poll(() => requests.map(({ method }) => method)).toEqual(['get']);
});

test('tells what a choice filled in once it is changed, and goes back to it', async () => {
  const requests = fakeServer();
  fakeEndpoint(`/applications/${app}/answers/colour`, () => {
    const story = { type: 'text', value: 'As red' };

    return { data: { filled: { story: { value: story, filled: story, in_conflict: false } } } };
  });
  await renderInApp(<Form />);
  const story = page.getByRole('textbox', { name: 'Story (optional)' });

  await page.getByRole('radio', { name: 'Red' }).click({ force: true });
  await expect.element(story).toHaveValue('As red');
  await expect.element(page.getByRole('button', { name: 'Use this answer' })).not.toBeInTheDocument();

  await story.fill('As blood');
  const goBack = page.getByRole('button', { name: 'Use this answer' });
  await expect.element(goBack).toHaveAccessibleDescription('Story This was filled in with: As red');
  goBack.element().focus();
  await userEvent.keyboard('{Enter}');

  await expect.element(story).toHaveValue('As red');
  await expect.element(story).toHaveFocus();
  await expect.element(goBack).not.toBeInTheDocument();
  await expect.poll(() => requests.at(-1)?.data).toEqual({ sequence: 3, value: 'As red' });
});

test('picks the option of another choice that a choice fills in, which can be changed', async () => {
  const requests = fakeServer();
  fakeEndpoint(`/applications/${app}/answers/town`, () => {
    const ward = { type: 'choice', value: { id: 'harbour', label: 'Harbour', value: null } };

    return { data: { filled: { ward: { value: ward, filled: ward, in_conflict: false } } } };
  });
  const town = node('town', 'choice', {
    label: 'Town',
    options: { source: 'inline', items: options('Brest', 'Lyon'), fills: [{ node: 'ward', column: null }] },
  });
  const ward = node('ward', 'choice', {
    label: 'Ward',
    options: { source: 'inline', items: options('Castle', 'Harbour') },
  });
  await renderInApp(<Form nodes={[node('page', 'page', { children: [town, ward] })]} />);
  const harbour = page.getByRole('radio', { name: 'Harbour' });

  await page.getByRole('radio', { name: 'Brest' }).click({ force: true });
  await expect.element(harbour).toBeChecked();
  // The server wrote it: the page has nothing to send for it.
  expect(requests.map(({ url }) => url).filter((url) => url.endsWith('/ward'))).toEqual([]);

  await page.getByRole('radio', { name: 'Castle' }).click({ force: true });
  await expect.element(harbour).not.toBeChecked();
  await expect.element(page.getByRole('button', { name: 'Use this answer' })).toBeVisible();
});

test('shows a read-only field as the choice fills it in, with nothing to change it by', async () => {
  fakeServer();
  fakeEndpoint(`/applications/${app}/answers/town`, () => {
    const region = { type: 'text', value: 'Brittany' };

    return { data: { filled: { region: { value: region, filled: region, in_conflict: false } } } };
  });
  const town = node('town', 'choice', {
    label: 'Town',
    options: {
      source: 'option_set',
      option_set_id: 'towns',
      version: 1,
      fills: [{ node: 'region', column: null }],
    },
  });
  const nodes = [
    node('page', 'page', { children: [town, node('region', 'text', { label: 'Region', read_only: true })] }),
  ];
  await renderInApp(<Form nodes={nodes} listed={{ town: options('Brest', 'Lyon') }} />);
  const region = page.getByRole('definition').first();

  await expect.element(region).toHaveTextContent('Nothing yet');
  await expect.element(page.getByRole('textbox')).not.toBeInTheDocument();

  await page.getByRole('radio', { name: 'Brest' }).click({ force: true });
  await expect.element(region).toHaveTextContent('Brittany');

  // It doesn't wait for the server to be blank.
  await page.getByRole('button', { name: /Clear/ }).click();
  await expect.element(region).toHaveTextContent('Nothing yet');
});
