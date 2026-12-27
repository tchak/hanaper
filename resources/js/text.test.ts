import { expect, test } from 'vite-plus/test';

import { folded, trimmed } from './text';

test('a text is searched without its capitals and its accents', () => {
  expect(folded("Côte-d'Or", 'en-GB')).toBe("cote-d'or");
});

test('a text is searched however its ligatures and its apostrophes are typed, as the server does', () => {
  expect(folded('Val-d’Oise', 'fr')).toBe("val-d'oise");
  expect(folded('L‘Œuvre de ma SŒUR', 'fr')).toBe("l'oeuvre de ma soeur");
  expect(folded('Ærø Straße', 'en-GB')).toBe('aerø strasse');
});

test('a text is searched with the signs that are no accent on a letter', () => {
  expect(folded('a^b`c', 'en-GB')).toBe('a^b`c');
});

test('a text is kept without the spaces around it', () => {
  expect(trimmed('\u0085 Ada  King \u00a0\n')).toBe('Ada  King');
  // No space to the server, though `trim()` takes it off.
  expect(trimmed('\ufeffAda')).toBe('\ufeffAda');
});
