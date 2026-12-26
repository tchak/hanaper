import { expect, test } from 'vite-plus/test';

import { canShow, withCell } from './cells';
import type { NodeType } from './types';

test.each<[NodeType, string, boolean]>([
  ['text', 'By the river', true],
  ['integer', '-12', true],
  ['integer', '12.5', false],
  ['integer', '2 133 111', false],
  ['float', '12.5', true],
  ['float', '0.1234', false],
  ['date', '1850-03-01', true],
  ['date', '01/03/1850', false],
  ['datetime', '1850-03-01T14:30:00', true],
  ['datetime', 'n/a', false],
  ['boolean', 'false', true],
  ['boolean', 'yes', false],
  ['date', '', true],
])('the field for a %s that has “%s”: %s', (type, cell, isShown) => {
  expect(canShow(type, cell, 3)).toBe(isShown);
});

test('withCell writes a cell, and leaves none that is blank', () => {
  expect(withCell({ notes: 'a' }, 'since', 'b')).toEqual({ notes: 'a', since: 'b' });
  expect(withCell({ notes: 'a', since: 'b' }, 'notes', '')).toEqual({ since: 'b' });
});
