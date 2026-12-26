import { describe, expect, test } from 'vite-plus/test';

import {
  columnsOf,
  countAfter,
  countBefore,
  type FilePreview,
  listedFields,
  listedOf,
  type StagedImport,
} from './optionImport';

const staged: StagedImport = {
  id: 'towns',
  count: 40,
  first: ['Paris', 'Lyon', 'Nice'],
  replace: { kept: 10, added: 30, removed: 5 },
  add: { added: 28, skipped: 12 },
  fills: [],
};

describe('the columns of a file', () => {
  const preview = {
    columns: 3,
    rows: [
      ['Code', 'Town', ''],
      ['75', 'Paris', 'x'],
      ['69', 'Lyon'],
    ],
    types: {
      first: [['text'], ['text'], ['text', 'integer']],
      others: [['text', 'integer'], ['text'], ['text', 'integer']],
    } satisfies FilePreview['types'],
  };

  test('are called what the first row calls them, when it names them', () => {
    expect(columnsOf(preview, true)).toEqual([
      { index: 0, header: 'Code', cells: ['75', '69'], types: ['text', 'integer'] },
      { index: 1, header: 'Town', cells: ['Paris', 'Lyon'], types: ['text'] },
      { index: 2, header: null, cells: ['x', ''], types: ['text', 'integer'] },
    ]);
  });

  test('have the first row among their cells otherwise', () => {
    expect(columnsOf(preview, false)[0]).toEqual({
      index: 0,
      header: null,
      cells: ['Code', '75', '69'],
      types: ['text'],
    });
  });
});

test('an import is told apart from the options that were filled in', () => {
  const rows = [
    { key: 0, id: 'a', label: ' Paris ', value: '', cells: {} },
    { key: 1, id: null, label: '', value: '', cells: {} },
    { key: 2, id: null, label: '', value: '69', cells: {} },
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

describe('the options a request with a file is told apart from', () => {
  test('are each sent under their place', () => {
    const listed = [
      { label: 'Paris', value: '75' },
      { label: 'Lyon', value: '' },
    ];

    expect(listedFields(listed)).toEqual({
      'listed[0][label]': 'Paris',
      'listed[0][value]': '75',
      'listed[1][label]': 'Lyon',
      'listed[1][value]': '',
    });
    expect(listedFields([])).toEqual({});
  });
});
