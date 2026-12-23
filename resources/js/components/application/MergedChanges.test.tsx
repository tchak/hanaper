import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import { renderInApp } from '../../testing/app';
import type { SchemaNode } from '../schema/types';
import type { SentAnswers } from './answers';
import { MergedChanges } from './MergedChanges';

function node(id: string, type: SchemaNode['type'], extra: Partial<SchemaNode> = {}): SchemaNode {
  return { id, type, label: id, description: null, audience: 'everyone', edits: 0, children: [], ...extra };
}

const nodes = [
  node('page', 'page', {
    children: [
      node('member', 'boolean', { label: 'Already a member' }),
      node('note', 'text', { label: 'Note', audience: 'reviewers', condition: ['=', 'node:member', true] }),
      node('children', 'repetition', { label: 'Children', children: [node('child', 'text', { label: 'First name' })] }),
    ],
  }),
];

const before: SentAnswers = {
  read_at: 1,
  sequence: 1,
  values: {
    member: { type: 'boolean', value: true },
    note: { type: 'text', value: 'Seen' },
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
const entry = {
  id: '1',
  type: 'correction',
  role: 'owner',
  user: 'ada@example.com',
  at: '2026-12-02T10:00:00Z',
} as const;

test('tells what a correction changed, and what that hid', async () => {
  const after: SentAnswers = {
    ...before,
    sequence: 2,
    values: { 'child:rb': { type: 'text', value: 'Byron' }, 'child:rc': { type: 'text', value: 'Anne' } },
  };
  await renderInApp(<MergedChanges origin="Lovelace" changes={{ entry, nodes, before, after }} />);

  await expect.element(page.getByRole('heading', { name: 'Answers corrected' })).toBeVisible();
  await expect.element(page.getByText(/by ada@example\.com on/)).toBeVisible();
  const told = page
    .getByRole('listitem')
    .elements()
    .map((item) => item.textContent);
  expect(told).toEqual([
    'Already a memberBeforeYesAfterNo',
    'NoteReviewers onlyBeforeSeenAfterNo answer',
    'Children, entry 2First nameBeforeAnnabellaAfterAnne',
  ]);
});

test('says so when no answer reads differently', async () => {
  await renderInApp(<MergedChanges origin="Lovelace" changes={{ entry, nodes, before, after: before }} />);

  await expect.element(page.getByText('Every answer still read the same afterwards.')).toBeVisible();
});
