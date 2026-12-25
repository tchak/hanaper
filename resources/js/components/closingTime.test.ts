import { expect, test } from 'vite-plus/test';

import { asMoment, asPicked } from './closingTime';

test.each([
  ['2026-12-31T23:59:00', 'Europe/Paris', '2026-12-31T22:59:00.000Z'],
  ['2026-07-14T23:59:00', 'Europe/Paris', '2026-07-14T21:59:00.000Z'],
  ['2026-12-31T23:59:00', 'America/Martinique', '2027-01-01T03:59:00.000Z'],
])('takes %s in %s for the moment it is there', (picked, timeZone, moment) => {
  expect(asMoment(picked, timeZone)).toBe(moment);
  expect(asPicked(moment, timeZone)).toBe(picked);
});

test('reads a moment as the server writes it', () => {
  expect(asPicked('2026-12-31T22:59:00Z', 'Europe/Paris')).toBe('2026-12-31T23:59:00');
});

test('takes a time that clocks skip for the one they jump to', () => {
  expect(asMoment('2027-03-28T02:30:00', 'Europe/Paris')).toBe('2027-03-28T01:30:00.000Z');
});
