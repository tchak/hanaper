import { expect, test } from 'vite-plus/test';

import { folded, trimmed } from './text';

test('a text is searched without its capitals and its accents', () => {
  expect(folded("Côte-d'Or", 'en-GB')).toBe("cote-d'or");
});

test('a text is kept without the spaces around it', () => {
  expect(trimmed('\u0085 Ada  King \u00a0\n')).toBe('Ada  King');
  // No space to the server, though `trim()` takes it off.
  expect(trimmed('\ufeffAda')).toBe('\ufeffAda');
});
