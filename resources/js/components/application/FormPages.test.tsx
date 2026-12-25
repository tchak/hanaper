import { beforeEach, expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../../testing/app';
import type { SchemaNode } from '../schema/types';
import type { SentAnswers } from './answers';
import { AnswerSummary } from './AnswerSummary';
import { ApplicationForm } from './ApplicationForm';

function node(id: string, type: SchemaNode['type'], extra: Partial<SchemaNode> = {}): SchemaNode {
  return { id, type, label: id, description: null, audience: 'everyone', edits: 0, children: [], ...extra };
}

const pages = [
  node('you', 'page', {
    label: 'About you',
    children: [node('name', 'text', { label: 'Name', required: true }), node('alone', 'boolean', { label: 'Alone' })],
  }),
  node('household', 'page', {
    label: 'Household',
    condition: ['=', 'node:alone', false],
    children: [node('partner', 'text', { label: 'Partner', required: true })],
  }),
  node('end', 'page', { label: 'Closing', children: [node('notes', 'text', { label: 'Notes' })] }),
];

const empty: SentAnswers = { read_at: 0, sequence: 0, values: {}, rows: {} };
let app = '';

beforeEach(() => {
  app = crypto.randomUUID();
  history.replaceState(history.state, '', location.pathname);
});

function Form() {
  return (
    <ApplicationForm
      path={`/applications/${app}`}
      action={`/applications/${app}/submission`}
      nodes={pages}
      answers={empty}
      listed={{}}
      fewOptions={7}
      maxRows={100}
      submission={{
        hasDefaultTeam: true,
        acceptsSubmissions: true,
        hasConfirmedEmail: true,
        allowsCorrections: true,
      }}
    />
  );
}

const steps = page.getByRole('tablist', { name: 'Pages' });
const heading = (name: string) => page.getByRole('heading', { level: 2, name });

test('shows a page at a time, the one the URL names', async () => {
  fakeServer();
  history.replaceState(history.state, '', `${location.pathname}?page=end`);
  await renderInApp(<Form />);

  await expect.element(heading('Closing')).toBeVisible();
  await expect.element(page.getByRole('textbox', { name: 'Name' })).not.toBeInTheDocument();
});

test('goes from page to page, which the URL and the history keep', async () => {
  fakeServer();
  await renderInApp(<Form />);

  await expect.element(heading('About you')).toBeVisible();
  await page.getByRole('button', { name: 'Next' }).click();

  await expect.element(heading('Household')).toHaveFocus();
  expect(new URLSearchParams(location.search).get('page')).toBe('household');
  await page.getByRole('textbox', { name: 'Partner' }).fill('Byron');
  await page.getByRole('button', { name: 'Next' }).click();
  await expect.element(heading('Closing')).toHaveFocus();

  // Back to the page before, as the browser goes back, the answers are as they were left.
  history.back();
  await expect.element(heading('Household')).toBeVisible();
  await expect.element(page.getByRole('textbox', { name: 'Partner' })).toHaveValue('Byron');
});

test('leaves out the pages the answers hide, and ticks those that are filled in', async () => {
  fakeServer();
  await renderInApp(<Form />);

  const step = (name: string) => steps.getByRole('tab', { name, exact: true });

  // The pages, and the step to review and submit them.
  await expect.poll(() => steps.getByRole('tab').length).toBe(4);
  await page.getByRole('switch', { name: 'Alone' }).click({ force: true });
  await expect.poll(() => steps.getByRole('tab').length).toBe(3);
  await expect.element(steps.getByRole('tab', { name: /Household/ })).not.toBeInTheDocument();

  // The page asks for a name, and one that asks for nothing is filled in from the start.
  await expect.element(step('About you')).toBeInTheDocument();
  await expect.element(step('Completed Closing')).toBeInTheDocument();
  await page.getByRole('textbox', { name: 'Name' }).fill('Ada');

  await page.getByRole('button', { name: 'Next' }).click();
  await expect.element(heading('Closing')).toBeVisible();
  await expect.element(step('Completed About you')).toBeInTheDocument();

  // The step after the pages is never ticked, and leaves nothing to go to next.
  await page.getByRole('button', { name: 'Next' }).click();
  await expect.element(heading('Review and submit')).toHaveFocus();
  expect(new URLSearchParams(location.search).get('page')).toBe('review-and-submit');
  await expect.element(step('Review and submit')).toBeInTheDocument();
  await expect.element(page.getByRole('button', { name: 'Next' })).not.toBeInTheDocument();
});

test('shows a summary a page at a time too', async () => {
  history.replaceState(history.state, '', `${location.pathname}?page=household`);
  await renderInApp(
    <AnswerSummary nodes={pages} answers={{ ...empty, values: { partner: { type: 'text', value: 'Byron' } } }} />,
  );

  await expect.element(heading('Household')).toBeVisible();
  await expect.element(page.getByRole('definition')).toHaveTextContent('Byron');
  await page.getByRole('button', { name: 'Previous' }).click();
  await expect.element(heading('About you')).toBeVisible();
});
