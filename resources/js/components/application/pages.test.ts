import { describe, expect, test } from 'vite-plus/test';

import type { SchemaNode } from '../schema/types';
import type { Answers } from './answers';
import { isComplete, pageIn, urlOf, visiblePages } from './pages';

function node(id: string, type: SchemaNode['type'], extra: Partial<SchemaNode> = {}): SchemaNode {
  return { id, type, label: id, description: null, audience: 'everyone', edits: 0, children: [], ...extra };
}

const answers = (values: Answers['values'], rows: Answers['rows'] = {}): Answers => ({ values, rows });

describe('the page shown', () => {
  const pages = [node('one', 'page'), node('two', 'page'), node('three', 'page')];
  const shown = visiblePages(pages, new Set(['two']));

  test('is the one the URL names', () => {
    expect(pageIn('/applications/app?page=three', shown)?.id).toBe('three');
  });

  test('is the first one when the URL names none that is shown', () => {
    expect(pageIn('/applications/app', shown)?.id).toBe('one');
    expect(pageIn('/applications/app?page=two', shown)?.id).toBe('one');
    expect(pageIn('/applications/app?page=gone', shown)?.id).toBe('one');
  });

  test('is named in the URL in place of another', () => {
    expect(urlOf('/applications/app?page=one&tab=x', 'three')).toBe('/applications/app?page=three&tab=x');
    expect(urlOf('/applications/app', 'one')).toBe('/applications/app?page=one');
  });
});

describe('a page', () => {
  const page = node('page', 'page', {
    children: [
      node('name', 'text', { required: true }),
      node('consents', 'boolean', { required: true }),
      node('nickname', 'text'),
      node('why', 'text', { required: true, condition: ['=', 'node:consents', false] }),
      node('children', 'repetition', { children: [node('child', 'text', { required: true })] }),
    ],
  });
  const done = {
    name: { type: 'text', value: 'Ada' },
    consents: { type: 'boolean', value: true },
  } as const;

  test('is complete once every required field it shows is answered', () => {
    expect(isComplete(page, answers(done), new Set(['why']))).toBe(true);
    expect(isComplete(page, answers({ ...done, name: { type: 'text', value: '  ' } }), new Set(['why']))).toBe(false);
  });

  test('is not complete while the server refuses one of its answers', () => {
    const refused = { nickname: 'The answer can be 10 characters long.' };

    expect(isComplete(page, answers(done), new Set(['why']), refused)).toBe(false);
  });

  test('asks a required switch to be on', () => {
    expect(isComplete(page, answers({ name: done.name }), new Set(['why']))).toBe(false);
  });

  test('asks nothing of what the answers hide, and asks each row of a repetition', () => {
    expect(isComplete(page, answers(done), new Set())).toBe(false);

    const rows = { children: [{ key: 'rbbb', position: 'a0' }] };
    expect(isComplete(page, answers(done, rows), new Set(['why']))).toBe(false);
    expect(isComplete(page, answers(done, rows), new Set(['why', 'child:rbbb']))).toBe(true);
    expect(
      isComplete(page, answers({ ...done, 'child:rbbb': { type: 'text', value: 'Byron' } }, rows), new Set(['why'])),
    ).toBe(true);
  });
});
