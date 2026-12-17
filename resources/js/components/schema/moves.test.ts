import { describe, expect, test } from 'vite-plus/test';

import { destinationsOf } from './moves';
import { limits, node } from './testFixtures';
import type { SchemaNode } from './types';

const section = (id: string, ...children: SchemaNode[]) => node(id, 'section', { children });
const repetition = (id: string, ...children: SchemaNode[]) => node(id, 'repetition', { children });

/** Where the node can go, each written as `in <parent>` or `after <node>`. */
function places(nodes: SchemaNode[], moved: SchemaNode): string[] {
  return destinationsOf(nodes, moved, limits).map(({ parent, after }) =>
    after ? `after ${after.id}` : `in ${parent?.id ?? 'form'}`,
  );
}

describe('where a node can be moved', () => {
  const name = node('name', 'text');
  const age = node('age', 'integer');
  const notes = node('notes', 'text');

  test('is first in what holds nodes, or after any node, in the order of the form', () => {
    expect(places([name, section('contact', age), notes], notes)).toEqual([
      'in form',
      'after name',
      'in contact',
      'after age',
    ]);
  });

  test('leaves out where it already is', () => {
    expect(places([name, age, notes], name)).toEqual(['after age', 'after notes']);
    expect(places([name, age, notes], age)).toEqual(['in form', 'after notes']);
    expect(places([name], name)).toEqual([]);
  });

  test('is never in the node itself', () => {
    const contact = section('contact', section('address', age));

    expect(places([contact, name], contact)).toEqual(['after name']);
  });

  test('is on the same side of a repetition', () => {
    const school = section('school');
    const nodes = [name, repetition('children', age, school), repetition('pets', notes)];

    expect(places(nodes, name)).toEqual(['after children', 'after pets']);
    expect(places(nodes, age)).toEqual(['in school', 'after school']);
    expect(places(nodes, notes)).toEqual([]);
  });

  test('keeps the sections it holds within the depth', () => {
    const nested = section('nested', section('inner'));
    const nodes = [section('one', section('two', section('three'))), nested];

    expect(places(nodes, nested)).toEqual(['in form', 'in one', 'after two']);
    expect(places([...nodes, section('flat')], section('flat'))).toEqual([
      'in form',
      'in one',
      'in two',
      'after three',
      'after two',
      'after one',
      'in nested',
      'in inner',
      'after inner',
    ]);
  });

  test('counts the depth anew in a repetition', () => {
    const children = repetition('children', section('school'));
    const nodes = [section('one', section('two', section('three'))), children];
    const inRepetition = [repetition('rows', section('a'), section('b'))];

    expect(places(nodes, children)).toContain('in three');
    expect(places(inRepetition, inRepetition[0]!.children[0]!)).toEqual(['after b']);
  });
});
