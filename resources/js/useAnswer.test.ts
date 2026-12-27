import { afterEach, expect, test, vi } from 'vite-plus/test';

import { ask } from './useAnswer';

interface Sent {
  url: string;
  signal: AbortSignal;
  answer: (response: Response) => void;
  fail: () => void;
}

/** A server that answers each question once it is told how. One that is taken back fails, as `fetch` has it. */
function server(): Sent[] {
  const sent: Sent[] = [];

  vi.spyOn(globalThis, 'fetch').mockImplementation(
    (url, init) =>
      new Promise<Response>((resolve, reject) => {
        const signal = init?.signal as AbortSignal;
        const fail = () => reject(new TypeError('Failed to fetch'));

        signal.addEventListener('abort', fail);
        sent.push({ url: String(url instanceof Request ? url.url : url), signal, answer: resolve, fail });
      }),
  );

  return sent;
}

afterEach(() => {
  vi.restoreAllMocks();
});

test('asks once for all that ask the same, and tells each of them', async () => {
  const sent = server();
  const [one, other, another] = [ask('/options?search=a'), ask('/options?search=a'), ask('/options?search=b')];

  expect(sent.map(({ url }) => url)).toEqual(['/options?search=a', '/options?search=b']);
  sent[0].answer(Response.json({ options: ['Ada'] }));
  sent[1].answer(Response.json({ options: ['Byron'] }));

  await expect(one.answer).resolves.toEqual({ options: ['Ada'] });
  await expect(other.answer).resolves.toEqual({ options: ['Ada'] });
  await expect(another.answer).resolves.toEqual({ options: ['Byron'] });
});

test('goes on with a question that others still wait for', async () => {
  const sent = server();
  const [one, other] = [ask('/options?search=c'), ask('/options?search=c')];

  one.giveUp();
  expect(sent[0].signal.aborted).toBe(false);
  // Whoever asks meanwhile is told with those that still wait.
  const late = ask('/options?search=c');
  sent[0].answer(Response.json({ options: [] }));

  await expect(other.answer).resolves.toEqual({ options: [] });
  await expect(late.answer).resolves.toEqual({ options: [] });
  expect(sent).toHaveLength(1);
});

test('takes back a question once all that asked gave up on it, and asks it anew for the next', async () => {
  const sent = server();
  const [one, other] = [ask('/options?search=d'), ask('/options?search=d')];

  one.giveUp();
  other.giveUp();
  expect(sent[0].signal.aborted).toBe(true);
  await expect(one.answer).rejects.toThrow();

  const next = ask('/options?search=d');
  expect(sent).toHaveLength(2);
  expect(sent[1].signal.aborted).toBe(false);
  sent[1].answer(Response.json({ options: ['Dora'] }));

  await expect(next.answer).resolves.toEqual({ options: ['Dora'] });
});

test('asks again a question that failed, or that the server refused', async () => {
  const sent = server();

  const lost = ask('/options?search=e');
  sent[0].fail();
  await expect(lost.answer).rejects.toThrow('Failed to fetch');

  const refused = ask('/options?search=e');
  sent[1].answer(new Response(null, { status: 500 }));
  await expect(refused.answer).rejects.toThrow('Answered with 500.');

  const again = ask('/options?search=e');
  sent[2].answer(Response.json({ options: [] }));
  await expect(again.answer).resolves.toEqual({ options: [] });
});

test('keeps no answer: a question is asked again once it was answered', async () => {
  const sent = server();

  const first = ask('/options?search=f');
  sent[0].answer(Response.json({ options: ['Flora'] }));
  await first.answer;
  ask('/options?search=f');

  expect(sent).toHaveLength(2);
});

test('leaves a later question alone when the one before it is given up late', async () => {
  const sent = server();

  const first = ask('/options?search=g');
  sent[0].answer(Response.json({ options: [] }));
  await first.answer;
  const second = ask('/options?search=g');
  // As when the answer came while its asker was leaving.
  first.giveUp();
  const third = ask('/options?search=g');

  expect(sent).toHaveLength(2);
  expect(sent[1].signal.aborted).toBe(false);
  sent[1].answer(Response.json({ options: ['Grace'] }));
  await expect(second.answer).resolves.toEqual({ options: ['Grace'] });
  await expect(third.answer).resolves.toEqual({ options: ['Grace'] });
});
