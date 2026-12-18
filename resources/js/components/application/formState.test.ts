import { expect, test } from 'vite-plus/test';

import type { SentAnswers } from './answers';
import type { Outcome, Request } from './autosave';
import { formOf } from './formState';

const sent = (sequence: number, name: string): SentAnswers => ({
  sequence,
  values: { name: { type: 'text', value: name } },
  rows: {},
});

function server() {
  const requests: Request[] = [];

  return { requests, send: async (request: Request) => (requests.push(request), { status: 'saved' as const }) };
}

test('is kept for its application, with the answers given since the server sent them', () => {
  const { send } = server();
  const application = crypto.randomUUID();
  const form = formOf('ada', application, sent(0, 'Ada'), send);

  form.answer({ id: 'name' }, null, { type: 'text', value: 'Ada King' });

  // Shown again with what the server sent then, as when the browser goes back to it.
  const again = formOf('ada', application, sent(0, 'Ada'), send);
  expect(again).toBe(form);
  expect(again.current().answers.values.name).toEqual({ type: 'text', value: 'Ada King' });
  expect(formOf('ada', crypto.randomUUID(), sent(0, 'Ada'), send)).not.toBe(form);
});

test('takes the answers the server sends once they are of a later sequence', () => {
  const { send } = server();
  const application = crypto.randomUUID();
  const form = formOf('ada', application, sent(0, 'Ada'), send);
  const seen: string[] = [];
  form.subscribe(() => seen.push('changed'));

  formOf('ada', application, sent(1, 'Ada Lovelace'), send).receive(sent(1, 'Ada Lovelace'));

  expect(form.current().answers.values.name).toEqual({ type: 'text', value: 'Ada Lovelace' });
  expect(seen).toEqual(['changed']);
});

test('writes rows and their changes with the sequence its answers were read at', async () => {
  const { requests, send } = server();
  const form = formOf('ada', crypto.randomUUID(), { ...sent(4, 'Ada'), rows: {} }, send);

  form.addRow({ id: 'children' }, 'lid-1');
  form.addRow({ id: 'children' }, 'lid-2');
  form.moveRow({ id: 'children' }, 1, -1);
  form.removeRow({ id: 'children' }, 'lid-1');
  await new Promise((resolve) => setTimeout(resolve, 0));

  expect(form.current().answers.rows.children.map((row) => row.key)).toEqual(['lid-2']);
  expect(requests.map(({ data }) => data.sequence)).toEqual([4, 4, 4, 4]);
  expect(requests.map(({ url }) => url.replace(/^\/applications\/[^/]+/, ''))).toEqual([
    '/rows',
    '/rows',
    '/rows/lid-2',
    '/rows/lid-1',
  ]);
});

test('has unsaved answers until they are saved, unless the form was stopped', async () => {
  let outcome: Outcome = { status: 'paused' };
  const form = formOf('ada', crypto.randomUUID(), sent(0, 'Ada'), async () => outcome);

  form.answer({ id: 'name' }, null, { type: 'text', value: 'Ada King' });
  await new Promise((resolve) => setTimeout(resolve, 0));
  expect(form.hasUnsaved()).toBe(true);

  outcome = { status: 'stopped', error: 'This application is no longer a draft.' };
  form.reopen();
  await new Promise((resolve) => setTimeout(resolve, 0));
  expect(form.hasUnsaved()).toBe(false);
});

test('forgets the forms of another user, whose answers are sent no more', async () => {
  const { requests, send } = server();
  const application = crypto.randomUUID();
  let outcome: Outcome = { status: 'unreachable' };
  const form = formOf('ada', application, sent(0, 'Ada'), async (request) => (await send(request), outcome));

  form.answer({ id: 'name' }, null, { type: 'text', value: 'Ada King' });
  await new Promise((resolve) => setTimeout(resolve, 0));
  expect(requests).toHaveLength(1);

  const again = formOf('byron', application, sent(0, 'Ada'), send);
  outcome = { status: 'saved' };
  form.resume();
  await new Promise((resolve) => setTimeout(resolve, 0));

  expect(again).not.toBe(form);
  expect(again.current().answers.values.name).toEqual({ type: 'text', value: 'Ada' });
  expect(requests).toHaveLength(1);
});

test('writes the rows that make room for one moved between two of the same position', async () => {
  const { requests, send } = server();
  const rows = [
    { id: 'rbbb', position: 'a0' },
    { id: 'rccc', position: 'a1' },
    { id: 'rddd', position: 'a1' },
  ];
  const form = formOf('ada', crypto.randomUUID(), { ...sent(4, 'Ada'), rows: { children: rows } }, send);

  form.moveRow({ id: 'children' }, 0, 1);
  await new Promise((resolve) => setTimeout(resolve, 0));

  expect(form.current().answers.rows.children.map((row) => row.key)).toEqual(['rccc', 'rbbb', 'rddd']);
  expect(requests.map(({ url }) => url.replace(/^\/applications\/[^/]+/, ''))).toEqual(['/rows/rddd', '/rows/rbbb']);
});

test('settles once what is on its way is saved, or kept from the server', async () => {
  const { promise: held, resolve: release } = Promise.withResolvers<void>();
  let outcome: Outcome = { status: 'saved' };
  const form = formOf('ada', crypto.randomUUID(), sent(0, 'Ada'), async () => (await held, outcome));

  form.answer({ id: 'name' }, null, { type: 'text', value: 'Ada King' }, { isTyped: true });
  form.flush();
  const settled = form.settled();
  form.answer({ id: 'age' }, null, { type: 'integer', value: 36 });
  release();
  expect(await settled).toMatchObject({ state: 'saved', refused: {} });

  outcome = { status: 'paused' };
  form.answer({ id: 'name' }, null, { type: 'text', value: 'Ada' });
  expect(await form.settled()).toMatchObject({ state: 'paused' });
});
