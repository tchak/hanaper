import { describe, expect, test } from 'vite-plus/test';

import { columnsOf, countAfter, countBefore, listedOf, type StagedImport } from './optionImport';

const staged: StagedImport = {
  id: 'towns',
  count: 40,
  first: ['Paris', 'Lyon', 'Nice'],
  replace: { kept: 10, added: 30, removed: 5 },
  add: { added: 28, skipped: 12 },
};

describe('the columns of a file', () => {
  const preview = {
    columns: 3,
    rows: [
      ['Code', 'Town', ''],
      ['75', 'Paris', 'x'],
      ['69', 'Lyon'],
    ],
  };

  test('are called what the first row calls them, when it names them', () => {
    expect(columnsOf(preview, true)).toEqual([
      { index: 0, header: 'Code', cells: ['75', '69'] },
      { index: 1, header: 'Town', cells: ['Paris', 'Lyon'] },
      { index: 2, header: null, cells: ['x', ''] },
    ]);
  });

  test('have the first row among their cells otherwise', () => {
    expect(columnsOf(preview, false)[1]).toEqual({ index: 1, header: null, cells: ['Town', 'Paris', 'Lyon'] });
  });
});

test('an import is told apart from the options that were filled in', () => {
  const rows = [
    { key: 0, id: 'a', label: ' Paris ', value: '' },
    { key: 1, id: null, label: '', value: '' },
    { key: 2, id: null, label: '', value: '69' },
  ];

  expect(listedOf(rows)).toEqual([
    { label: 'Paris', value: '' },
    { label: '', value: '69' },
  ]);
});

test('a choice has the options of an import, or those it had and the ones it lacked', () => {
  expect(countBefore(staged)).toBe(15);
  expect(countAfter(staged, 'replace')).toBe(40);
  expect(countAfter(staged, 'add')).toBe(43);
});
