import { expect, test } from 'vite-plus/test';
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
