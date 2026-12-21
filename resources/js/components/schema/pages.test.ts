import { describe, expect, test } from 'vite-plus/test';

import { pageHolding, pageToShow } from './pages';
import { node } from './testFixtures';

const address = node('address', 'section', { children: [node('city', 'text')] });
const [contact, work, review] = [
  node('contact', 'page', { children: [address] }),
  node('work', 'page'),
  node('review', 'page'),
];

test('a node is on the page that holds it, however deep', () => {
  expect(pageHolding([work, contact], 'city')).toBe('contact');
  expect(pageHolding([work, contact], 'work')).toBe('work');
  expect(pageHolding([work, contact], 'gone')).toBeNull();
  expect(pageHolding([work, contact], null)).toBeNull();
});

describe('the page shown once the pages changed', () => {
  test('is the one that was added', () => {
    expect(pageToShow([contact, review], [contact, work, review], 'contact', true)).toBe('work');
    expect(pageToShow([], [contact], null, false)).toBe('contact');
  });

  test('stays the one that was shown while it is there', () => {
    expect(pageToShow([contact, work, review], [review, contact], 'review', false)).toBe('review');
    // One that somebody else added doesn't take its place.
    expect(pageToShow([contact, review], [contact, work, review], 'contact', false)).toBe('contact');
  });

  test('is the one ahead of the one that is gone, or the first', () => {
    expect(pageToShow([contact, work, review], [contact, work], 'review', false)).toBe('work');
    expect(pageToShow([contact, work, review], [work, review], 'contact', false)).toBe('work');
    expect(pageToShow([contact], [], 'contact', false)).toBeNull();
  });
});
