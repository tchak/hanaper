import { beforeEach, expect, onTestFinished, test, vi } from 'vite-plus/test';
import { page, userEvent } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../../testing/app';
import type { SchemaNode } from '../schema/types';
import type { SentAnswers } from './answers';
import { ApplicationForm } from './ApplicationForm';
import type { Conflict } from './changes';
import { forgetForms } from './formState';

function node(id: string, type: SchemaNode['type'], extra: Partial<SchemaNode> = {}): SchemaNode {
  return { id, type, label: id, description: null, audience: 'everyone', edits: 0, children: [], ...extra };
}

const pages = [
  node('about', 'page', {
    label: 'About you',
    children: [
      node('name', 'text', { label: 'Name', required: true }),
      node('children', 'repetition', {
        label: 'Children',
        children: [node('child', 'text', { label: 'First name' })],
      }),
    ],
  }),
];

const main: SentAnswers = {
  read_at: 2,
  sequence: 2,
  values: {
    name: { type: 'text', value: 'Ada' },
    'child:rb': { type: 'text', value: 'Byron' },
    'child:rc': { type: 'text', value: 'Annabella' },
  },
  rows: {
    children: [
      { id: 'rb', position: 'a0' },
      { id: 'rc', position: 'a1' },
    ],
  },
};

const named = (value: string): SentAnswers => ({ ...main, values: { ...main.values, name: { type: 'text', value } } });

beforeEach(() => {
  forgetForms();
  history.replaceState(history.state, '', location.pathname);
});

const review = () => history.replaceState(history.state, '', `${location.pathname}?page=review-and-submit`);

function Correction({
  answers = main,
  conflicts = [],
  path = '/applications/app',
  outcomeUrl,
}: {
  answers?: SentAnswers;
  conflicts?: Conflict[];
  path?: string;
  outcomeUrl?: string;
}) {
  return (
    <ApplicationForm
      path={path}
      action="/applications/app/correction/merge"
      nodes={pages}
      answers={answers}
      listed={{}}
      fewOptions={3}
      maxRows={100}
      correction={{ id: 'correction', main, conflicts }}
      outcomeUrl={outcomeUrl}
    />
  );
}

const sent = (requests: { method: string; url: string }[]) => requests.map(({ method, url }) => `${method} ${url}`);

test('tells what an answer was, and gives it back', async () => {
  const requests = fakeServer();
  await renderInApp(<Correction />);
  const name = page.getByRole('textbox', { name: 'Name', exact: true });

  await expect.element(page.getByText('You changed this from:')).not.toBeInTheDocument();
  await name.fill('Ada King');
  await expect.element(page.getByText('You changed this from:')).toBeVisible();
  await expect
    .element(page.getByRole('button', { name: 'Undo' }))
    .toHaveAccessibleDescription('Name You changed this from: Ada');
  await page.getByRole('button', { name: 'Undo' }).click();

  await expect.element(name).toHaveValue('Ada');
  await expect.element(page.getByText('You changed this from:')).not.toBeInTheDocument();
  await expect.poll(() => sent(requests).at(-1)).toBe('delete /applications/app/answers/name');
});

test('leaves the focus on what a button that goes was about, for whoever goes by the keyboard', async () => {
  fakeServer();
  const conflicts: Conflict[] = [{ type: 'answer', field: 'name', row: null }];
  await renderInApp(<Correction answers={named('Ada King')} conflicts={conflicts} />);
  const name = page.getByRole('textbox', { name: 'Name', exact: true });
  const press = async (button: string) => {
    page.getByRole('button', { name: button }).element().focus();
    await userEvent.keyboard('{Enter}');
  };

  await press('Keep mine');
  await expect.element(name).toHaveFocus();
  await press('Undo');
  await expect.element(name).toHaveValue('Ada');
  await expect.element(name).toHaveFocus();

  await page.getByRole('button', { name: 'Remove' }).first().click();
  await press('Put back');
  await expect.element(page.getByRole('group', { name: 'Entry 1 of 2' })).toHaveFocus();
});

test('puts back an entry it removed', async () => {
  const requests = fakeServer();
  await renderInApp(<Correction />);

  await page.getByRole('button', { name: 'Remove' }).first().click();
  await expect.element(page.getByRole('button', { name: 'Put back' })).toHaveFocus();
  await expect
    .element(page.getByRole('button', { name: 'Put back' }))
    .toHaveAccessibleDescription('You removed this entry: Byron');
  await page.getByRole('button', { name: 'Put back' }).click();

  await expect.element(page.getByRole('textbox', { name: 'First name (optional)' }).first()).toHaveValue('Byron');
  await expect
    .poll(() => sent(requests))
    .toEqual(['put /applications/app/rows/rb', 'delete /applications/app/rows/rb']);
});

test('sends the corrections once they are saved, after telling what they change', async () => {
  const requests = fakeServer();
  await renderInApp(<Correction />);

  await page.getByRole('textbox', { name: 'Name', exact: true }).click();
  await userEvent.keyboard(' King');
  await page.getByRole('button', { name: 'Next' }).click();

  await expect.element(page.getByRole('heading', { name: 'Your changes' })).toBeVisible();
  const [before, now] = [0, 1].map((index) => page.getByRole('definition').nth(index));
  await expect.element(before).toHaveTextContent('Ada');
  await expect.element(now).toHaveTextContent('Ada King');
  await page.getByRole('button', { name: 'Send corrections' }).click();

  await expect
    .poll(() => sent(requests))
    .toEqual(['put /applications/app/answers/name', 'post /applications/app/correction/merge']);
});

test('offers to send nothing while nothing is changed', async () => {
  fakeServer();
  review();
  await renderInApp(<Correction />);

  await expect.element(page.getByText("You haven't changed anything yet.")).toBeVisible();
  await expect.element(page.getByRole('button', { name: 'Send corrections' })).toBeDisabled();
});

test('has the user choose between their answer and the latest before it is sent', async () => {
  const requests = fakeServer();
  review();
  await renderInApp(
    <Correction answers={named('Ada King')} conflicts={[{ type: 'answer', field: 'name', row: null }]} />,
  );
  const send = page.getByRole('button', { name: 'Send corrections' });

  await expect
    .element(page.getByRole('heading', { name: 'Some of what you changed was changed meanwhile' }))
    .toBeVisible();
  await expect.element(send).toBeDisabled();

  await page.getByRole('button', { name: 'Previous' }).click();
  await expect.element(page.getByText('Somebody else changed this answer meanwhile. The latest is:')).toBeVisible();
  await page.getByRole('button', { name: 'Keep mine' }).click();
  await expect
    .poll(() => requests.map(({ url, data }) => [url, data]))
    .toEqual([['/applications/app/answers/name', { sequence: 2, value: 'Ada King' }]]);

  await page.getByRole('button', { name: 'Next' }).click();
  await expect.element(send).toBeEnabled();
});

test('has the user settle an entry that was removed while they changed it', async () => {
  const requests = fakeServer();
  const conflict: Conflict = {
    type: 'row_deleted',
    repetition: 'children',
    row: 'rd',
    position: 'a2',
    values: { child: { type: 'text', value: 'Ralph' } },
  };
  await renderInApp(<Correction conflicts={[conflict]} />);

  await expect.element(page.getByText('Ralph')).toBeVisible();
  await page.getByRole('button', { name: 'Put it back' }).click();

  await expect.element(page.getByRole('textbox', { name: 'First name (optional)' }).nth(2)).toHaveValue('Ralph');
  await expect.element(page.getByText('Added', { exact: true })).toBeVisible();
  await expect.poll(() => sent(requests)).toEqual(['put /applications/app/rows/rd']);
});

test('has the user settle an entry they removed that was changed meanwhile', async () => {
  const requests = fakeServer();
  const answers = { ...main, rows: { children: [main.rows.children[1]] } };
  await renderInApp(
    <Correction answers={answers} conflicts={[{ type: 'row_changed', repetition: 'children', row: 'rb' }]} />,
  );

  await expect.element(page.getByText('An entry you removed was changed meanwhile. It is now:')).toBeVisible();
  await expect.element(page.getByRole('button', { name: 'Put back' })).not.toBeInTheDocument();
  await page.getByRole('button', { name: 'Keep it' }).click();

  await expect.element(page.getByRole('textbox', { name: 'First name (optional)' }).first()).toHaveValue('Byron');
  await expect.poll(() => sent(requests)).toEqual(['delete /applications/app/rows/rb']);
});

test('saves the corrections of a reviewer at the address of their own', async () => {
  const requests = fakeServer();
  const path = '/repositories/grant/applications/app/correction';
  await renderInApp(<Correction path={path} />);

  await page.getByRole('textbox', { name: 'Name', exact: true }).fill('Ada King');

  await expect.poll(() => sent(requests)).toEqual([`put ${path}/answers/name`]);
});

test('offers what filled in an answer apart from the latest one only when they differ', async () => {
  fakeServer();
  const filled = (value: string): SentAnswers => ({ ...named('Ada King'), filled: { name: { type: 'text', value } } });
  const screen = await renderInApp(<Correction answers={filled('Ada')} />);

  await expect.element(page.getByText('You changed this from:')).toBeVisible();
  await expect.element(page.getByRole('button', { name: 'Use this answer' })).not.toBeInTheDocument();

  await screen.unmount();
  forgetForms();
  await renderInApp(<Correction answers={filled('Augusta')} />);
  await expect.element(page.getByText('You changed this from:')).toBeVisible();
  await page.getByRole('button', { name: 'Use this answer' }).click();
  await expect.element(page.getByRole('textbox', { name: 'Name', exact: true })).toHaveValue('Augusta');
});

test('tells a reviewer what their correction does to the fields for them only', async () => {
  const desk = node('desk', 'text', { label: 'Desk', audience: 'reviewers' });
  const nodes = pages.map((page) => ({ ...page, children: [...page.children, desk] }));
  const at = (answers: SentAnswers, value: string): SentAnswers => ({
    ...answers,
    values: { ...answers.values, desk: { type: 'text', value } },
  });
  const outcome = { nodes, before: at(main, 'North'), after: at(named('Ada King'), 'South') };
  const spy = vi.spyOn(window, 'fetch').mockImplementation(async () => Response.json(outcome));
  onTestFinished(() => spy.mockRestore());
  fakeServer();
  review();
  await renderInApp(<Correction answers={named('Ada King')} outcomeUrl="/correction/outcome" />);

  await expect.element(page.getByRole('heading', { name: 'In the fields for reviewers only' })).toBeVisible();
  await expect.element(page.getByText('South')).toBeVisible();
  // What the form shows it changes is told once.
  expect(page.getByText('Ada King').elements()).toHaveLength(1);
  expect(spy).toHaveBeenCalledExactlyOnceWith('/correction/outcome', expect.anything());
});
