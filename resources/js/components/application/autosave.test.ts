import { afterEach, beforeEach, describe, expect, test, vi } from 'vite-plus/test';

import { Autosave, type Outcome, type Request, requestFor } from './autosave';

/** A server that answers each request once it is told how, in the order they came. */
function server() {
  const requests: Request[] = [];
  const answers: ((outcome: Outcome) => void)[] = [];

  return {
    requests,
    send: (request: Request) => {
      requests.push(request);

      return new Promise<Outcome>((resolve) => answers.push(resolve));
    },
    /** Answers the oldest request that is still waiting, then lets the queue go on. */
    answer: async (outcome: Outcome = { status: 'saved' }) => {
      answers.shift()?.(outcome);
      await vi.advanceTimersByTimeAsync(0);
    },
  };
}

const sent = (requests: Request[]) =>
  requests.map(({ method, url, data }) => `${method} ${url} ${JSON.stringify(data)}`);

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe('the answers of a form', () => {
  test('are sent one after the other, in the order they were given', async () => {
    const { requests, send, answer } = server();
    const autosave = new Autosave({ send, path: '/applications/app' });

    autosave.write({ kind: 'add_row', repetition: 'children', lid: 'lid-1', position: 'a0' }, 0);
    autosave.write({ kind: 'answer', key: 'name:lid-1', value: 'Ada' }, 0);
    expect(sent(requests)).toEqual([
      'post /applications/app/rows {"repetition":"children","lid":"lid-1","position":"a0","sequence":0}',
    ]);

    await answer();
    expect(sent(requests).at(-1)).toBe('put /applications/app/answers/name:lid-1 {"sequence":0,"value":"Ada"}');
    await answer();
    expect(autosave.snapshot().state).toBe('saved');
  });

  test('that are typed are sent once the typing stops, or the field is left', async () => {
    const { requests, send, answer } = server();
    const autosave = new Autosave({ send, path: '/applications/app', pause: 500 });

    autosave.write({ kind: 'answer', key: 'name', value: 'A' }, 0, { isTyped: true });
    await vi.advanceTimersByTimeAsync(300);
    autosave.write({ kind: 'answer', key: 'name', value: 'Ada' }, 0, { isTyped: true });
    await vi.advanceTimersByTimeAsync(300);
    expect(requests).toEqual([]);
    expect(autosave.snapshot().state).toBe('saving');

    await vi.advanceTimersByTimeAsync(200);
    expect(sent(requests)).toEqual(['put /applications/app/answers/name {"sequence":0,"value":"Ada"}']);
    await answer();

    autosave.write({ kind: 'answer', key: 'name', value: 'Ada King' }, 0, { isTyped: true });
    autosave.flush();
    expect(requests).toHaveLength(2);
  });

  test('are only told of when their saving stands otherwise', async () => {
    const { send, answer } = server();
    const seen: string[] = [];
    const autosave = new Autosave({ send, path: '/applications/app', onChange: ({ state }) => seen.push(state) });

    autosave.write({ kind: 'answer', key: 'name', value: 'Ada' }, 0);
    await answer();
    autosave.flush();
    autosave.flush();

    expect(seen).toEqual(['saving', 'saved']);
  });

  test('go by the last one given to a field while the others wait', async () => {
    const { requests, send, answer } = server();
    const autosave = new Autosave({ send, path: '/applications/app' });

    autosave.write({ kind: 'answer', key: 'colour', value: 'red' }, 0);
    autosave.write({ kind: 'answer', key: 'colour', value: 'blue' }, 0);
    autosave.write({ kind: 'answer', key: 'colour', value: 'green' }, 0);
    await answer();
    await answer();

    // What was on its way when it changed is sent all the same, then the last.
    expect(requests.map(({ data }) => data.value)).toEqual(['red', 'green']);
  });

  test('that change a row add up while they wait', async () => {
    const { requests, send, answer } = server();
    const autosave = new Autosave({ send, path: '/applications/app' });

    autosave.write({ kind: 'answer', key: 'name', value: 'Ada' }, 0);
    autosave.write({ kind: 'change_row', repetition: 'children', row: 'rbbb', position: 'a1' }, 0);
    autosave.write({ kind: 'change_row', repetition: 'children', row: 'rbbb', deleted: true }, 0);
    await answer();

    expect(sent(requests).at(-1)).toBe('put /applications/app/rows/rbbb {"position":"a1","deleted":true,"sequence":0}');
  });

  test('are sent again, in the same order, until they reach the server', async () => {
    const { requests, send, answer } = server();
    const autosave = new Autosave({ send, path: '/applications/app', retries: [1000, 5000] });

    autosave.write({ kind: 'answer', key: 'name', value: 'Ada' }, 0);
    autosave.write({ kind: 'answer', key: 'age', value: 36 }, 0);
    await answer({ status: 'unreachable' });
    expect(autosave.snapshot().state).toBe('retrying');

    // Given again in the meantime, a field is sent with its last answer.
    autosave.write({ kind: 'answer', key: 'name', value: 'Ada King' }, 0);
    await vi.advanceTimersByTimeAsync(1000);
    expect(autosave.snapshot().state).toBe('retrying');
    await answer({ status: 'unreachable' });
    await vi.advanceTimersByTimeAsync(4999);
    expect(requests).toHaveLength(2);

    autosave.resume();
    await answer();
    await answer();
    expect(requests.map(({ data }) => data.value)).toEqual(['Ada', 'Ada King', 'Ada King', 36]);
    expect(autosave.snapshot().state).toBe('saved');
  });

  test('that a field refuses are told by the field, until one is saved', async () => {
    const { send, answer } = server();
    const autosave = new Autosave({ send, path: '/applications/app' });

    autosave.write({ kind: 'answer', key: 'age', value: 3.5 }, 0);
    await answer({ status: 'refused', error: 'The answer has to be a whole number.' });
    expect(autosave.snapshot()).toEqual({
      state: 'saved',
      refused: { age: 'The answer has to be a whole number.' },
      stopped: null,
      isOutdated: false,
    });

    autosave.write({ kind: 'answer', key: 'age', value: 3 }, 0);
    await answer();
    expect(autosave.snapshot().refused).toEqual({});
  });

  test('stop once the form can no longer be written to', async () => {
    const { requests, send, answer } = server();
    const autosave = new Autosave({ send, path: '/applications/app' });

    autosave.write({ kind: 'answer', key: 'name', value: 'Ada' }, 0);
    autosave.write({ kind: 'answer', key: 'age', value: 36 }, 0);
    await answer({ status: 'stopped', error: 'This application has been submitted.', isOutdated: true });

    expect(requests).toHaveLength(1);
    expect(autosave.snapshot()).toMatchObject({
      state: 'stopped',
      stopped: 'This application has been submitted.',
      isOutdated: true,
    });
    expect(autosave.hasPending()).toBe(true);
  });
});

test('a write names the sequence its form was read at', () => {
  expect(
    requestFor('/applications/app', {
      write: { kind: 'change_row', repetition: 'children', row: 'lid-1', deleted: false },
      sequence: 4,
    }),
  ).toEqual({
    method: 'put',
    url: '/applications/app/rows/lid-1',
    data: { deleted: false, sequence: 4 },
  });
});

test('a row the server refused is told by its repetition, and the writes to it are taken back', async () => {
  const { requests, send, answer } = server();
  const refusedWrites: string[] = [];
  const autosave: Autosave = new Autosave({
    send,
    path: '/applications/app',
    onRefused: (write) => {
      refusedWrites.push(write.kind);
      autosave.drop((later) => later.kind === 'answer' && later.key === 'name:lid-1');
    },
  });

  autosave.write({ kind: 'add_row', repetition: 'children', lid: 'lid-1', position: 'a0' }, 0);
  autosave.write({ kind: 'answer', key: 'name:lid-1', value: 'Ada' }, 0);
  autosave.write({ kind: 'answer', key: 'age', value: 36 }, 0);
  await answer({ status: 'refused', error: 'A repetition holds 2 rows at most.' });
  await answer();

  expect(refusedWrites).toEqual(['add_row']);
  expect(requests.map(({ url }) => url)).toEqual(['/applications/app/rows', '/applications/app/answers/age']);
  expect(autosave.snapshot()).toMatchObject({
    state: 'saved',
    refused: { children: 'A repetition holds 2 rows at most.' },
  });
});

test('writes wait once the session ended, and go on once the form is shown again', async () => {
  const { requests, send, answer } = server();
  const autosave = new Autosave({ send, path: '/applications/app' });

  autosave.write({ kind: 'answer', key: 'name', value: 'Ada' }, 0);
  await answer({ status: 'paused' });
  autosave.write({ kind: 'answer', key: 'age', value: 36 }, 0);
  autosave.resume();
  expect(requests).toHaveLength(1);
  expect(autosave.snapshot().state).toBe('paused');
  expect(autosave.hasPending()).toBe(true);

  autosave.reopen();
  await answer();
  await answer();
  expect(requests.map(({ data }) => data.value)).toEqual(['Ada', 'Ada', 36]);
  expect(autosave.snapshot().state).toBe('saved');
});

test('writes go on past one to a field that left the form, which is out of date until it is shown again', async () => {
  const { requests, send, answer } = server();
  const autosave = new Autosave({ send, path: '/applications/app' });

  autosave.write({ kind: 'answer', key: 'phone', value: '01' }, 0);
  autosave.write({ kind: 'answer', key: 'name', value: 'Ada' }, 0);
  await answer({ status: 'gone' });
  await answer();

  expect(requests.map(({ data }) => data.value)).toEqual(['01', 'Ada']);
  expect(autosave.snapshot()).toMatchObject({ state: 'saved', refused: {}, isOutdated: true });

  autosave.reopen();
  expect(autosave.snapshot().isOutdated).toBe(false);
  expect(requests).toHaveLength(2);
});

test('writes that were stopped go on once the form is shown again', async () => {
  const { requests, send, answer } = server();
  const autosave = new Autosave({ send, path: '/applications/app' });

  autosave.write({ kind: 'answer', key: 'name', value: 'Ada' }, 0);
  await answer({ status: 'stopped', error: 'This action is unauthorized.' });
  autosave.reopen();
  await answer();

  expect(requests).toHaveLength(2);
  expect(autosave.snapshot()).toMatchObject({ state: 'saved', stopped: null });
});

test('a write that was stopped gives way to a later one to the same field', async () => {
  const { requests, send, answer } = server();
  const autosave = new Autosave({ send, path: '/applications/app' });

  autosave.write({ kind: 'answer', key: 'name', value: 'Ada' }, 0);
  autosave.write({ kind: 'answer', key: 'name', value: 'Ada King' }, 0);
  await answer({ status: 'stopped', error: 'This action is unauthorized.' });
  autosave.reopen();
  await answer();

  expect(requests.map(({ data }) => data.value)).toEqual(['Ada', 'Ada King']);
  expect(autosave.snapshot()).toMatchObject({ state: 'saved', stopped: null });
});

test('a change of a row that the server refused is told until one of the row is saved', async () => {
  const { send, answer } = server();
  const autosave = new Autosave({ send, path: '/applications/app' });

  autosave.write({ kind: 'change_row', repetition: 'children', row: 'rbbb', deleted: true }, 0);
  await answer({ status: 'refused', error: '' });
  expect(autosave.snapshot().refused).toEqual({ 'children rbbb': '' });

  autosave.write({ kind: 'change_row', repetition: 'children', row: 'rccc', position: 'a2' }, 0);
  await answer();
  expect(autosave.snapshot().refused).toEqual({ 'children rbbb': '' });

  autosave.write({ kind: 'change_row', repetition: 'children', row: 'rbbb', deleted: false }, 0);
  await answer();
  expect(autosave.snapshot().refused).toEqual({});
});
