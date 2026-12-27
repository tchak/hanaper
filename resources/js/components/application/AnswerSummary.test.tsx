import { expect, onTestFinished, test, vi } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { renderInApp } from '../../testing/app';
import type { SchemaNode } from '../schema/types';
import { AnswerSummary } from './AnswerSummary';

function node(id: string, type: SchemaNode['type'], extra: Partial<SchemaNode> = {}): SchemaNode {
  return { id, type, label: id, description: null, audience: 'everyone', edits: 0, children: [], ...extra };
}

const pages = [
  node('page', 'page', {
    label: 'About you',
    children: [
      node('advice', 'notice', { label: 'Have your passport at hand.' }),
      node('name', 'text', { label: 'Name' }),
      node('member', 'boolean', { label: 'Already a member' }),
      node('number', 'text', { label: 'Member number', condition: ['=', 'node:member', true] }),
      node('height', 'float', { label: 'Height', unit: 'cm' }),
      node('children', 'repetition', {
        label: 'Children',
        children: [node('child', 'text', { label: 'First name' }), node('born', 'date', { label: 'Born' })],
      }),
    ],
  }),
];

test('writes out the answers under their questions, leaving out what the answers hid', async () => {
  await renderInApp(
    <AnswerSummary
      nodes={pages}
      answers={{
        read_at: 1,
        sequence: 1,
        values: {
          name: { type: 'text', value: 'Ada' },
          number: { type: 'text', value: '1815' },
          'child:rbbb': { type: 'text', value: 'Byron' },
          'born:rbbb': { type: 'date', value: '1816-01-10' },
        },
        rows: { children: [{ id: 'rbbb', position: 'a0' }] },
      }}
    />,
  );

  const labels = ['Name', 'Already a member', 'Height', 'First name', 'Born'];
  const answer = (label: string) => page.getByRole('definition').nth(labels.indexOf(label));

  await expect.element(page.getByRole('heading', { name: 'About you' })).toBeVisible();
  expect(
    page
      .getByRole('term')
      .elements()
      .map((term) => term.textContent),
  ).toEqual(labels);
  await expect.element(answer('Name')).toHaveTextContent('Ada');
  // A switch never switched on is off, which hides the member number given while it was on.
  await expect.element(answer('Already a member')).toHaveTextContent('No');
  await expect.element(answer('Height')).toHaveTextContent('Not answered');
  await expect.element(page.getByText('Entry 1 of 1')).toBeVisible();
  await expect.element(answer('Born')).toHaveTextContent('10 Jan 1816');
  await expect.element(page.getByText('Have your passport at hand.')).not.toBeInTheDocument();
  await expect.element(page.getByRole('textbox')).not.toBeInTheDocument();
});

test('puts what is for the reviewers only in cards, one for those that follow each other', async () => {
  const audience = 'reviewers';
  const form = [
    node('page', 'page', {
      children: [
        node('name', 'text', { label: 'Name' }),
        node('note', 'text', { label: 'Note', audience }),
        // Left out of the summary, so it doesn't part the note from the assessment.
        node('advice', 'notice', { label: 'Take your time.' }),
        node('assessment', 'section', {
          label: 'Assessment',
          audience,
          children: [node('score', 'integer', { label: 'Score', audience })],
        }),
        node('email', 'text', { label: 'Email' }),
        node('verdict', 'text', { label: 'Verdict', audience }),
      ],
    }),
  ];

  await renderInApp(
    <AnswerSummary
      nodes={form}
      answers={{ read_at: 1, sequence: 1, values: { note: { type: 'text', value: 'Promising' } }, rows: {} }}
    />,
  );

  const cards = page.getByRole('group', { name: 'Reviewers only' });
  const termsOf = (card: Element) => [...card.querySelectorAll('dt')].map((term) => term.textContent);

  await expect.element(cards.first().getByText('Promising')).toBeVisible();
  // The section is in the card of the note, and gets none of its own.
  expect(cards.elements().map(termsOf)).toEqual([['Note', 'Score'], ['Verdict']]);
});

test('groups the answers of a field set under its title', async () => {
  const address = node('address', 'field_set', {
    label: 'Address',
    children: [node('city', 'text', { label: 'City' })],
  });
  const values = { city: { type: 'text' as const, value: 'Paris' } };
  await renderInApp(
    <AnswerSummary
      nodes={[node('page', 'page', { children: [address] })]}
      answers={{ read_at: 1, sequence: 1, values, rows: {} }}
    />,
  );

  await expect.element(page.getByRole('group', { name: 'Address' }).getByText('Paris')).toBeVisible();
});

test('numbers the sections but for those for the reviewers only', async () => {
  const audience = 'reviewers';
  const form = [
    node('page', 'page', {
      children: [
        node('contact', 'section', { label: 'Contact', children: [node('address', 'section', { label: 'Address' })] }),
        node('assessment', 'section', { label: 'Assessment', audience }),
        node('project', 'section', { label: 'Project' }),
      ],
    }),
  ];

  await renderInApp(<AnswerSummary nodes={form} answers={{ read_at: 1, sequence: 1, values: {}, rows: {} }} />);

  for (const name of ['1. Contact', '1.1. Address', 'Assessment', '2. Project']) {
    await expect.element(page.getByRole('heading', { name, exact: true })).toBeVisible();
  }
});

test('lists the answers a field had, next to one that was changed', async () => {
  const versions = [
    {
      id: '1',
      kind: 'draft',
      user: 'ada@example.com',
      at: '2026-12-01T10:00:00Z',
      answer: { type: 'integer', value: 2 },
      unit: 'm',
    },
    { id: '2', kind: 'owner_correction', user: 'ada@example.com', at: '2026-12-02T10:00:00Z', answer: null, unit: 'm' },
    {
      id: '3',
      kind: 'reviewer_correction',
      at: '2026-12-03T10:00:00Z',
      answer: { type: 'float', value: 180.5 },
      unit: 'cm',
    },
    {
      id: '4',
      kind: 'owner_correction',
      user: 'ada@example.com',
      at: '2026-12-04T10:00:00Z',
      answer: { type: 'float', value: 170 },
      unit: 'cm',
      filled_from: { by: 'option', choice: 'Size' },
    },
    {
      id: '5',
      kind: null,
      at: '2026-12-05T10:00:00Z',
      answer: { type: 'float', value: 190 },
      unit: 'cm',
      filled_from: { by: 'option', choice: null },
    },
    { id: '6', kind: null, at: '2026-12-06T10:00:00Z', answer: null, unit: 'cm' },
  ];
  const fetched = vi.spyOn(window, 'fetch').mockImplementation(async () => Response.json({ versions }));
  onTestFinished(() => fetched.mockRestore());

  await renderInApp(
    <AnswerSummary
      nodes={pages}
      answers={{ read_at: 1, sequence: 4, values: { height: { type: 'float', value: 180.5 } }, rows: {} }}
      history={{ path: '/applications/1', changed: ['height'] }}
    />,
  );

  const button = page.getByRole('button', { name: /^History of/ });
  expect(button.elements()).toHaveLength(1);
  await button.click();

  const dialog = page.getByRole('dialog', { name: 'History of “Height”' });
  await expect.element(dialog.getByRole('listitem').first()).toBeVisible();
  const told = dialog
    .getByRole('listitem')
    .elements()
    .map((item) => item.textContent.replaceAll('\u00a0', ' '));
  expect(told[0]).toMatch(/^Submitted answerby ada@example\.com on .*2 m$/);
  expect(told[1]).toMatch(/^Corrected.*No answer$/);
  // Each is counted in the unit the field had then.
  expect(told[2]).toMatch(/^Corrected by a reviewer(?!by).*180\.5 cm$/);
  expect(told[3]).toMatch(/^Correctedby ada@example\.com on .*170 cmFilled in from “Size”$/);
  // Nobody answered these: another answer did, or hid the field.
  expect(told[4]).toMatch(/^Filled in automatically(?!by).*190 cmFilled in from another answer$/);
  expect(told[5]).toMatch(/^Cleared automatically(?!by).*No answer$/);
  expect(fetched.mock.calls.map(([url]) => url)).toEqual(['/applications/1/answers/height/versions']);

  await dialog.getByRole('button', { name: 'Close' }).click();
  await expect.element(dialog).not.toBeInTheDocument();
});
