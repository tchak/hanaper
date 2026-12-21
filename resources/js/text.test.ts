import { expect, test } from 'vite-plus/test';

import { folded } from './text';

test('a text is searched without its capitals and its accents', () => {
  expect(folded("Côte-d'Or", 'en-GB')).toBe("cote-d'or");
});
