import { expect, test } from 'vite-plus/test';

import type { FilledFields, SentAnswers, Shown } from './answers';
import type { Outcome, Request } from './autosave';
import type { Conflict, SentCorrection } from './changes';
import { formOf } from './formState';

const sent = (sequence: number, name: string, read_at = sequence): SentAnswers => ({
  read_at,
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
  expect(formOf('ada', `/applications/${crypto.randomUUID()}`, sent(0, 'Ada'), send)).not.toBe(form);
});

test('takes the answers the server sends once they were read later than those it has', () => {
  const { send } = server();
  const application = crypto.randomUUID();
  const form = formOf('ada', application, sent(0, 'Ada'), send);
  const seen: string[] = [];
  form.subscribe(() => seen.push('changed'));

  formOf('ada', application, sent(1, 'Ada Lovelace'), send).receive(sent(1, 'Ada Lovelace'));

  expect(form.current().answers.values.name).toEqual({ type: 'text', value: 'Ada Lovelace' });
  expect(seen).toEqual(['changed']);

  // As the browser's history has them.
  expect(form.receive(sent(0, 'Ada'))).toBe(true);
  expect(form.current().answers.values.name).toEqual({ type: 'text', value: 'Ada Lovelace' });
});

test('takes what another owner changed of a draft, whose sequence stays the same', () => {
  const { send } = server();
  const form = formOf('ada', `/applications/${crypto.randomUUID()}`, sent(0, 'Ada', 100), send);

  form.receive(sent(0, 'Byron', 200));
  expect(form.current().answers.values.name).toEqual({ type: 'text', value: 'Byron' });

  // As the browser's history has them.
  expect(form.receive(sent(0, 'Ada', 100))).toBe(true);
  expect(form.current().answers.values.name).toEqual({ type: 'text', value: 'Byron' });
});

test('asks again for answers that were read before its last write was saved', async () => {
  const form = formOf('ada', `/applications/${crypto.randomUUID()}`, sent(0, 'Ada', 100), async () => ({
    status: 'saved',
    at: 300,
  }));

  form.answer({ id: 'name' }, null, { type: 'text', value: 'Ada King' });
  await form.settled();

  expect(form.receive(sent(0, 'Ada', 200))).toBe(false);
  expect(form.current().answers.values.name).toEqual({ type: 'text', value: 'Ada King' });

  expect(form.receive(sent(0, 'Ada Lovelace', 400))).toBe(true);
  expect(form.current().answers.values.name).toEqual({ type: 'text', value: 'Ada Lovelace' });
});

test('keeps the answers the server refused over those it sends, but for those in a row that is gone', async () => {
  const send = async ({ url }: Request): Promise<Outcome> =>
    url.endsWith('/answers/age') ? { status: 'saved' } : { status: 'refused', error: 'Too long.' };
  const rows = { children: [{ id: 'rbbb', position: 'a0' }] };
  const form = formOf('ada', `/applications/${crypto.randomUUID()}`, { ...sent(0, 'Ada', 100), rows }, send);

  form.answer({ id: 'name' }, null, { type: 'text', value: 'Ada King' });
  form.answer({ id: 'child' }, 'rbbb', { type: 'text', value: 'Byron' });
  form.removeRow({ id: 'children' }, 'rbbb');
  await form.settled();
  form.receive(sent(0, 'Ada', 200));

  expect(form.current().answers.values).toEqual({ name: { type: 'text', value: 'Ada King' } });
  // The row is as the server has it again.
  expect(form.current().saving.refused).toEqual({ name: 'Too long.' });
});

test('keeps an answer the server refused in a row it added, which the server sends by its id', async () => {
  const send = async ({ url }: Request): Promise<Outcome> =>
    url.endsWith('/rows') ? { status: 'saved', id: 'rbbb' } : { status: 'refused', error: 'Too long.' };
  const form = formOf('ada', `/applications/${crypto.randomUUID()}`, sent(0, 'Ada', 100), send);

  form.addRow({ id: 'children' }, 'lid-1');
  form.answer({ id: 'child' }, 'lid-1', { type: 'text', value: 'George Gordon' });
  await form.settled();
  form.receive({ ...sent(0, 'Ada', 200), rows: { children: [{ id: 'rbbb', position: 'a0' }] } });

  expect(form.current().answers.rows.children).toEqual([{ key: 'rbbb', position: 'a0' }]);
  expect(form.current().answers.values['child:rbbb']).toEqual({ type: 'text', value: 'George Gordon' });
  expect(form.current().saving.refused).toEqual({ 'child:rbbb': 'Too long.' });
  expect(form.hasUnsaved()).toBe(true);
});

test('gives up the row it added to a repetition that left the form, and what was written in it', async () => {
  const requests: string[] = [];
  const form = formOf('ada', `/applications/${crypto.randomUUID()}`, sent(0, 'Ada'), async ({ url }) => {
    requests.push(url);

    return { status: 'gone' };
  });

  form.addRow({ id: 'children' }, 'lid-1');
  form.answer({ id: 'child' }, 'lid-1', { type: 'text', value: 'Byron' });
  await form.settled();

  expect(requests).toHaveLength(1);
  expect(form.current().answers.rows.children).toEqual([]);
  expect(form.current().saving).toMatchObject({ state: 'saved', refused: {}, isOutdated: true });
});

test('writes rows and their changes with the sequence its answers were read at', async () => {
  const { requests, send } = server();
  const form = formOf('ada', `/applications/${crypto.randomUUID()}`, { ...sent(4, 'Ada'), rows: {} }, send);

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
  const form = formOf('ada', `/applications/${crypto.randomUUID()}`, sent(0, 'Ada'), async () => outcome);

  form.answer({ id: 'name' }, null, { type: 'text', value: 'Ada King' });
  await new Promise((resolve) => setTimeout(resolve, 0));
  expect(form.hasUnsaved()).toBe(true);

  outcome = { status: 'stopped', error: 'This application is no longer a draft.' };
  form.reopen();
  await new Promise((resolve) => setTimeout(resolve, 0));
  expect(form.hasUnsaved()).toBe(false);
});

test('has unsaved answers while the server refuses one, unless its row is gone', async () => {
  const send = async ({ url }: Request): Promise<Outcome> =>
    url.includes('/answers/') ? { status: 'refused', error: 'Too long.' } : { status: 'saved' };
  const form = formOf('ada', `/applications/${crypto.randomUUID()}`, sent(0, 'Ada'), send);

  form.addRow({ id: 'children' }, 'lid-1');
  form.answer({ id: 'child' }, 'lid-1', { type: 'text', value: 'Byron' });
  await form.settled();
  expect(form.hasUnsaved()).toBe(true);

  form.removeRow({ id: 'children' }, 'lid-1');
  await form.settled();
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
  const form = formOf(
    'ada',
    `/applications/${crypto.randomUUID()}`,
    { ...sent(4, 'Ada'), rows: { children: rows } },
    send,
  );

  form.moveRow({ id: 'children' }, 0, 1);
  await new Promise((resolve) => setTimeout(resolve, 0));

  expect(form.current().answers.rows.children.map((row) => row.key)).toEqual(['rccc', 'rbbb', 'rddd']);
  expect(requests.map(({ url }) => url.replace(/^\/applications\/[^/]+/, ''))).toEqual(['/rows/rddd', '/rows/rbbb']);
});

test('settles once what is on its way is saved, or kept from the server', async () => {
  const { promise: held, resolve: release } = Promise.withResolvers<void>();
  let outcome: Outcome = { status: 'saved' };
  const form = formOf('ada', `/applications/${crypto.randomUUID()}`, sent(0, 'Ada'), async () => (await held, outcome));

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

const children = [
  { id: 'rb', position: 'a0' },
  { id: 'rc', position: 'a1' },
];

/** The form of a correction, made by a user who changed the name, and an application changed twice since it was sent. */
function correcting(conflicts: Conflict[] = [], rows = children) {
  const { requests, send } = server();
  const main: SentAnswers = {
    read_at: 2,
    sequence: 2,
    values: {
      name: { type: 'text', value: 'Ada Lovelace' },
      'child:rb': { type: 'text', value: 'Byron' },
      'child:rc': { type: 'text', value: 'Annabella' },
    },
    rows: { children },
  };
  const answers: SentAnswers = {
    ...main,
    values: { ...main.values, name: { type: 'text', value: 'Ada King' } },
    rows: { children: rows },
  };
  const correction: SentCorrection = { id: crypto.randomUUID(), main, conflicts };
  const form = formOf('ada', '/applications/app', answers, send, correction);

  return {
    form,
    main,
    correction,
    sent: async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));

      return requests.map(
        ({ method, url, data }) => `${method} ${url.replace('/applications/app', '')} ${JSON.stringify(data)}`,
      );
    },
  };
}

test('keeps a form for each correction, apart from the draft of the application', () => {
  const { send } = server();
  const { form, main, correction } = correcting();

  expect(formOf('ada', '/applications/app', main, send, correction)).toBe(form);
  expect(formOf('ada', '/applications/app', main, send)).not.toBe(form);
  expect(formOf('ada', '/applications/app', main, send, { ...correction, id: 'another' })).not.toBe(form);
});

test('gives up what was changed of an answer for that of the latest version', async () => {
  const { form, sent } = correcting([{ type: 'answer', field: 'name', row: null }]);

  form.revertAnswer({ id: 'name' }, null);

  expect(form.current().answers.values.name).toEqual({ type: 'text', value: 'Ada Lovelace' });
  expect(form.current().correction?.conflicts).toEqual([]);
  expect(await sent()).toEqual(['delete /answers/name {}']);
});

test('settles a conflict by answering again, from the latest version', async () => {
  const { form, sent } = correcting([
    { type: 'answer', field: 'name', row: null },
    { type: 'answer', field: 'child', row: 'rb' },
  ]);

  form.answer({ id: 'name' }, null, { type: 'text', value: 'Ada King' });

  expect(form.current().correction?.conflicts).toEqual([{ type: 'answer', field: 'child', row: 'rb' }]);
  expect(await sent()).toEqual(['put /answers/name {"sequence":2,"value":"Ada King"}']);
});

test('puts a row back as the latest version has it, and sends nothing else of what was changed in it', async () => {
  const { form, sent } = correcting();

  form.answer({ id: 'child' }, 'rb', { type: 'text', value: 'George' }, { isTyped: true });
  form.answer({ id: 'name' }, null, { type: 'text', value: 'Ada' }, { isTyped: true });
  form.revertRow({ id: 'children' }, 'rb');
  form.flush();

  expect(form.current().answers.values['child:rb']).toEqual({ type: 'text', value: 'Byron' });
  expect(await sent()).toEqual(['delete /rows/rb {}', 'put /answers/name {"sequence":2,"value":"Ada"}']);
});

test('puts back a row it removed, in its place', async () => {
  const { form, sent } = correcting([{ type: 'row_changed', repetition: 'children', row: 'rb' }], [children[1]]);

  form.revertRow({ id: 'children' }, 'rb');

  expect(form.current().answers.rows.children.map(({ key }) => key)).toEqual(['rb', 'rc']);
  expect(form.current().correction?.conflicts).toEqual([]);
  expect(await sent()).toEqual(['delete /rows/rb {}']);
});

test('puts back a row that was removed meanwhile, with what was changed in it', async () => {
  const conflict: Conflict = {
    type: 'row_deleted',
    repetition: 'children',
    row: 'rd',
    position: 'a0V',
    values: { child: { type: 'text', value: 'Ralph' } },
  };
  const { form, sent } = correcting([conflict]);

  form.restoreDeletedRow(conflict);

  expect(form.current().answers.rows.children.map(({ key }) => key)).toEqual(['rb', 'rd', 'rc']);
  expect(form.current().answers.values['child:rd']).toEqual({ type: 'text', value: 'Ralph' });
  expect(form.current().correction?.conflicts).toEqual([]);
  expect(await sent()).toEqual(['put /rows/rd {"deleted":false,"sequence":2}']);
});

test('leaves the answers of a later sequence until those on their way are saved', async () => {
  const { form, main, correction } = correcting();
  const later = { ...main, read_at: 3, sequence: 3 };

  form.answer({ id: 'name' }, null, { type: 'text', value: 'Ada' });
  expect(form.receive(later, correction)).toBe(false);
  expect(form.current().answers.values.name).toEqual({ type: 'text', value: 'Ada' });

  await form.settled();
  expect(form.receive(later, correction)).toBe(true);
  expect(form.current().answers.values.name).toEqual({ type: 'text', value: 'Ada Lovelace' });
});

const text = (value: string): Shown => ({ type: 'text', value });
const option = (id: string): Shown => ({ type: 'choice', value: { id, label: id, value: null } });
const filledWith = (value: string): FilledFields => ({
  country: { value: text(value), filled: text(value), in_conflict: false },
});

test('takes what the server filled in from a choice, in the row of the choice', async () => {
  const rows = { stays: [{ id: 'rb', position: 'a0' }] };
  const form = formOf('ada', `/applications/${crypto.randomUUID()}`, { ...sent(0, 'Ada'), rows }, async () => ({
    status: 'saved',
    filled: filledWith('Italy'),
  }));

  form.answer({ id: 'place' }, 'rb', option('rome'));
  await form.settled();

  expect(form.current().answers.values['country:rb']).toEqual(text('Italy'));
  expect(form.current().answers.filled).toEqual({ 'country:rb': text('Italy') });
});

test('keeps what was given to a field since the choice that fills it in was made', async () => {
  const requests: Request[] = [];
  const form = formOf('ada', `/applications/${crypto.randomUUID()}`, sent(0, 'Ada'), async (request) => {
    requests.push(request);

    return request.url.endsWith('/place') ? { status: 'saved', filled: filledWith('Italy') } : { status: 'saved' };
  });

  form.answer({ id: 'place' }, null, option('rome'));
  form.answer({ id: 'country' }, null, text('Italia'));
  await form.settled();

  expect(form.current().answers.values.country).toEqual(text('Italia'));
  expect(form.current().answers.filled).toEqual({ country: text('Italy') });
  expect(requests).toHaveLength(2);
});

test('takes what was filled in over an answer the server refused', async () => {
  const form = formOf('ada', `/applications/${crypto.randomUUID()}`, sent(0, 'Ada'), async ({ url }) =>
    url.endsWith('/place')
      ? { status: 'saved', filled: { ...filledWith('Italy'), name: null } }
      : { status: 'refused', error: 'Too long.' },
  );

  form.answer({ id: 'country' }, null, text('A country'));
  form.answer({ id: 'name' }, null, text('A name'));
  form.answer({ id: 'place' }, null, option('rome'));
  await form.settled();

  expect(form.current().answers.values.country).toEqual(text('Italy'));
  // Nothing filled this one in.
  expect(form.current().answers.values.name).toEqual(text('A name'));
  expect(form.current().saving.refused).toEqual({ name: 'Too long.' });
});

test('goes back to the latest version of what a choice filled in, and settles its conflicts', async () => {
  const main: SentAnswers = {
    read_at: 2,
    sequence: 2,
    values: { place: option('oslo'), country: text('Norge'), city: text('Oslo') },
    filled: { country: text('Norway') },
    rows: {},
  };
  const conflicts: Conflict[] = [
    { type: 'answer', field: 'country', row: null },
    { type: 'answer', field: 'city', row: null },
  ];
  const corrected = { ...main, values: { place: option('rome'), country: text('Italy'), city: text('Rome') } };
  const form = formOf(
    'ada',
    `/applications/${crypto.randomUUID()}`,
    { ...corrected, filled: { country: text('Italy') } },
    async () => ({
      status: 'saved',
      filled: { country: null, city: { value: text('Rome'), filled: null, in_conflict: true } },
    }),
    { id: crypto.randomUUID(), main, conflicts },
  );

  form.revertAnswer({ id: 'place' }, null);
  await form.settled();

  expect(form.current().answers.values).toEqual({ ...main.values, city: text('Rome') });
  expect(form.current().answers.filled).toEqual(main.filled);
  expect(form.current().correction?.conflicts).toEqual([conflicts[1]]);
});
