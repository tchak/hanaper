import { beforeEach, expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { fakeServer, renderInApp } from '../../testing/app';
import type { SchemaNode } from '../schema/types';
import type { SentAnswers } from './answers';
import { AnswerSummary } from './AnswerSummary';
import { AssessmentButton, AssessmentForm } from './AssessmentForm';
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
        children: [
          node('child', 'text', { label: 'First name' }),
          node('remark', 'text', { label: 'Remark', audience: 'reviewers' }),
        ],
      }),
      node('score', 'integer', { label: 'Score', audience: 'reviewers', required: true }),
    ],
  }),
];

const main: SentAnswers = {
  read_at: 1,
  sequence: 1,
  values: { name: { type: 'text', value: 'Ada' }, 'child:rb': { type: 'text', value: 'Byron' } },
  rows: { children: [{ id: 'rb', position: 'a0' }] },
};
const scored: SentAnswers = { ...main, values: { ...main.values, score: { type: 'integer', value: 7 } } };

const path = '/repositories/repo/applications/app/assessment';

beforeEach(() => {
  forgetForms();
  history.replaceState(history.state, '', location.pathname);
});

function Assessment({
  answers = main,
  conflicts = [],
  nodes = pages,
}: {
  answers?: SentAnswers;
  conflicts?: Conflict[];
  nodes?: SchemaNode[];
}) {
  return (
    <AssessmentForm
      path={path}
      nodes={nodes}
      assessment={{ id: 'review', main, answers, conflicts, listed: {}, few_options: 3, max_rows: 100 }}
    />
  );
}

const sent = (requests: { method: string; url: string }[]) => requests.map(({ method, url }) => `${method} ${url}`);
const submit = page.getByRole('button', { name: 'Submit' });

test('only the fields for the reviewers are there to fill in', async () => {
  fakeServer();
  await renderInApp(<Assessment />);

  await expect.element(page.getByRole('textbox', { name: 'Score' })).toBeVisible();
  await expect.element(page.getByRole('textbox', { name: 'Remark (optional)' })).toBeVisible();
  await expect.element(page.getByRole('textbox', { name: 'Name' })).not.toBeInTheDocument();
  await expect.element(page.getByText('Ada', { exact: true })).toBeVisible();
  // The entries are the applicant's.
  await expect.element(page.getByRole('button', { name: 'Remove' })).not.toBeInTheDocument();
  await expect.element(submit).toBeDisabled();
});

test('submits what was answered once it is saved, from the page it is on', async () => {
  const requests = fakeServer();
  await renderInApp(<Assessment />);

  await page.getByRole('textbox', { name: 'Remark (optional)' }).fill('A poet');
  await expect.element(page.getByText('1 change to submit')).toBeVisible();
  await submit.click();

  await expect.poll(() => sent(requests)).toEqual([`put ${path}/answers/remark:rb`, `post ${path}/merge?page=about`]);
});

test('holds back what somebody else changed until it is settled', async () => {
  fakeServer();
  await renderInApp(<Assessment answers={scored} conflicts={[{ type: 'answer', field: 'score', row: null }]} />);

  await expect.element(page.getByText(/^Somebody else changed this answer meanwhile/)).toBeVisible();
  await expect.element(page.getByRole('alert').getByRole('link', { name: 'About you' })).toBeVisible();
  await expect.element(submit).toBeDisabled();
});

test('holds nothing back for what the answers hide, until they show it again', async () => {
  fakeServer();
  const nodes = [
    node('about', 'page', {
      label: 'About you',
      children: [
        node('score', 'integer', { label: 'Score', audience: 'reviewers' }),
        node('late', 'boolean', { label: 'Late', audience: 'reviewers' }),
        node('excuse', 'text', { label: 'Excuse', audience: 'reviewers', condition: ['=', 'node:late', true] }),
      ],
    }),
  ];
  const answers: SentAnswers = {
    ...scored,
    values: { ...scored.values, late: { type: 'boolean', value: true }, excuse: { type: 'text', value: 'Snow' } },
  };
  await renderInApp(
    <Assessment nodes={nodes} answers={answers} conflicts={[{ type: 'answer', field: 'excuse', row: null }]} />,
  );
  const late = page.getByRole('switch', { name: 'Late' });
  await expect.element(submit).toBeDisabled();

  await late.click({ force: true });
  await expect.element(page.getByText(/^Somebody else changed this answer meanwhile/)).not.toBeInTheDocument();
  await expect.element(page.getByRole('alert')).not.toBeInTheDocument();
  await expect.element(submit).toBeEnabled();

  await late.click({ force: true });
  await expect.element(page.getByText(/^Somebody else changed this answer meanwhile/)).toBeVisible();
  await expect.element(submit).toBeDisabled();
});

test('discards what was answered', async () => {
  const requests = fakeServer();
  await renderInApp(<Assessment answers={scored} />);

  await page.getByRole('button', { name: 'Discard' }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Discard' }).click();

  await expect.poll(() => sent(requests)).toEqual([`delete ${path}?page=about`]);
});

test('leaves an entry the applicant removed to be given up only', async () => {
  fakeServer();
  const conflict: Conflict = {
    type: 'row_deleted',
    repetition: 'children',
    row: 'rx',
    position: 'a1',
    values: { remark: { type: 'text', value: 'A lord' } },
  };
  await renderInApp(<Assessment conflicts={[conflict]} />);

  await expect.element(page.getByText(/A lord/)).toBeVisible();
  await expect.element(page.getByRole('button', { name: 'Put it back' })).not.toBeInTheDocument();
  await expect.element(page.getByRole('button', { name: 'Leave it removed' })).toBeVisible();
});

test('each card leads to answering it', async () => {
  const requests = fakeServer();
  await renderInApp(
    <AnswerSummary
      nodes={pages}
      answers={main}
      cardAction={(card) => <AssessmentButton path={path} page="about" card={card} hasAssessment={false} />}
    />,
  );
  await page.getByRole('button', { name: 'Answer' }).last().click();

  await expect.poll(() => sent(requests)).toEqual([`post ${path}?page=about&card=score`]);
});

test('starts at the card it is entered from', async () => {
  fakeServer();
  history.replaceState(history.state, '', `${location.pathname}?page=about&card=score`);
  await renderInApp(<Assessment />);

  const card = page.getByRole('group', { name: 'Reviewers only' }).last();
  await expect.element(card).toHaveFocus();
  await expect.element(card.getByRole('textbox', { name: 'Score' })).toBeVisible();
});
