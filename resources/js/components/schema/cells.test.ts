import { expect, test } from 'vite-plus/test';

import { canShow, cellNaming, nameable, namedBy, withCell } from './cells';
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

test('a cell names the option whose value it is, or else whose label', () => {
  const mild = { id: 'a', label: 'Mild', value: 'sea' };
  const sea = { id: 'b', label: 'sea', value: null };
  const dry = { id: 'c', label: 'Dry', value: null };
  const climates = [sea, mild, dry];

  expect(namedBy(climates, 'sea')).toBe(mild);
  expect(namedBy(climates, ' Dry ')).toBe(dry);
  expect(namedBy(climates, 'Mild')).toBe(mild);
  expect(namedBy(climates, 'dry')).toBeUndefined();
  // By its id least of all.
  expect(namedBy(climates, 'c')).toBeUndefined();

  expect(climates.map(cellNaming)).toEqual(['sea', 'sea', 'Dry']);
  // The one that is called what another is worth has nothing to be told from it by.
  expect(nameable(climates)).toEqual([mild, dry]);
});
