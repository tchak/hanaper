import { expect, test } from 'vite-plus/test';
import { page } from 'vite-plus/test/browser/context';

import type { AggregateFillable, NodeType } from '../schema/types';
import { renderInApp } from '../../testing/app';
import Applications from '../../pages/Repositories/Applications';

function fillable(id: string, label: string, type: NodeType, repetition: string | null = null): AggregateFillable {
  return { id, label, type, description: null, audience: 'everyone', path: [], repetition, removed: false };
}

const columns = [
  fillable('name', 'Name', 'text'),
  fillable('kids', 'Children', 'repetition'),
  fillable('kid', 'First name', 'text', 'kids'),
];

function application(id: string, rows: { id: string; name: string }[]) {
  return {
    id,
    short_id: id,
    state: 'submitted' as const,
    submitted_at: '2026-12-19T10:00:00Z',
    submitted_by: 'ada@example.com',
    team: 'Rockets',
    labels: [],
    values: { name: { type: 'text' as const, value: `Applicant ${id}` } },
    rows: rows.map((row) => ({
      repetition: 'kids',
      id: row.id,
      values: { kid: { type: 'text' as const, value: row.name } },
    })),
  };
}

async function open() {
  await renderInApp(
    <Applications
      title="Applications to Grants"
      repository={{ id: 'repo', short_id: 'td41', name: 'Grants', description: null, state: 'published' }}
      organization={{ id: 'org', name: 'Council' }}
      applications={{
        data: [
          application('a1', [
            { id: 'r1', name: 'Alice' },
            { id: 'r2', name: 'Bob' },
          ]),
          application('a2', []),
        ],
        current_page: 1,
        last_page: 1,
        total: 2,
        prev_page_url: null,
        next_page_url: null,
      }}
      moved={[]}
      columns={columns}
      views={[{ id: 'view', name: 'Answers' }]}
      view={{ id: 'view', name: 'Answers', columns: ['id', 'node:name', 'node:kid'] }}
      has_history={false}
      can={{ update: false }}
    />,
  );
}

test('shows the rows of an application under it once unfolded', async () => {
  await open();

  const table = page.getByRole('treegrid', { name: 'Submitted applications' });

  await expect.element(table.getByRole('row', { name: /a1/ })).toBeVisible();
  await expect.element(table.getByRole('gridcell', { name: 'Applicant a1' })).toBeVisible();
  // Folded at first, and an application without rows has nothing to unfold.
  await expect.element(table.getByRole('gridcell', { name: 'Alice' })).not.toBeInTheDocument();
  expect(table.getByRole('row', { name: /a2/ }).getByRole('button').elements()).toHaveLength(0);

  await table.getByRole('row', { name: /a1/ }).getByRole('button').click();

  await expect.element(table.getByRole('gridcell', { name: 'Alice' })).toBeVisible();
  await expect.element(table.getByRole('gridcell', { name: 'Bob' })).toBeVisible();
  // A row's line is named by its repetition and its id.
  await expect.element(table.getByRole('rowheader', { name: 'Children r1' })).toBeVisible();
});

test('exports the view as a spreadsheet', async () => {
  await open();

  await page.getByRole('button', { name: 'Export' }).click();

  const path = '/repositories/repo/views/view/export';

  for (const [name, format] of [
    ['Excel (.xlsx)', 'xlsx'],
    ['OpenDocument (.ods)', 'ods'],
    ['CSV (.csv)', 'csv'],
  ]) {
    await expect.element(page.getByRole('menuitem', { name })).toHaveAttribute('href', `${path}?format=${format}`);
  }
});
