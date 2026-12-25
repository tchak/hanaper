import { expect, test } from 'vite-plus/test';

import { outcomeOf } from './send';

const answered = (status: number, data: unknown = '') => ({
  status,
  data: typeof data === 'string' ? data : JSON.stringify(data),
});

test('a write the server took is saved', () => {
  expect(outcomeOf(answered(204))).toEqual({ status: 'saved' });
  expect(outcomeOf({ ...answered(204), headers: { 'x-saved-at': '1700' } })).toEqual({ status: 'saved', at: 1700 });
});

test('a choice that is saved comes with what it filled in', () => {
  const filled = { country: { value: null, filled: null, in_conflict: false }, since: null };

  expect(outcomeOf(answered(200, { filled }))).toEqual({ status: 'saved', filled });
});

test('a write to what is no longer in the form is told apart from one the form can no longer make', () => {
  expect(outcomeOf(answered(410, { message: 'The form has no such field.' }))).toEqual({ status: 'gone' });
});

test('a write the server could not take then is sent again', () => {
  for (const status of [408, 429, 502, 503, 504]) {
    expect(outcomeOf(answered(status))).toEqual({ status: 'unreachable' });
  }
});

test('a write that would fail the same way again is refused, with what the server said', () => {
  expect(outcomeOf(answered(422, { message: 'Invalid.', errors: { value: ['Too long.'] } }))).toEqual({
    status: 'refused',
    error: 'Too long.',
  });
  expect(outcomeOf(answered(500, { message: 'Server Error' }))).toEqual({ status: 'refused', error: 'Server Error' });
  expect(outcomeOf(answered(413, '<html>'))).toEqual({ status: 'refused', error: '' });
});

test('a write made once the session ended waits for the user to be signed in again', () => {
  expect(outcomeOf(answered(401, { message: 'Unauthenticated.' }))).toEqual({ status: 'paused' });
  expect(outcomeOf(answered(419))).toEqual({ status: 'paused' });
});

test('a write the form can no longer make stops the others', () => {
  expect(outcomeOf(answered(403, { message: 'This action is unauthorized.' }))).toEqual({
    status: 'stopped',
    error: 'This action is unauthorized.',
  });
});

test('a write to an application submitted meanwhile has the page loaded again', () => {
  expect(outcomeOf(answered(409, { message: 'This application is no longer a draft.' }))).toEqual({
    status: 'stopped',
    error: 'This application is no longer a draft.',
    isOutdated: true,
  });
});

test('stops when the page shows what the application never was', () => {
  const data = JSON.stringify({ message: 'Invalid.', errors: { sequence: ['This page is out of date.'] } });

  expect(outcomeOf({ status: 422, data })).toEqual({ status: 'stopped', error: 'This page is out of date.' });
});
