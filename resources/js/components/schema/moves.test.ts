import { describe, expect, test } from 'vite-plus/test';

import { destinationsOf } from './moves';
import { limits, node } from './testFixtures';
import type { SchemaNode } from './types';

const section = (id: string, ...children: SchemaNode[]) => node(id, 'section', { children });
const fieldSet = (id: string, ...children: SchemaNode[]) => node(id, 'field_set', { children });
const repetition = (id: string, ...children: SchemaNode[]) => node(id, 'repetition', { children });

/** Where the node can go on a page made of the nodes, each written as `in <parent>` or `after <node>`. */
function places(nodes: SchemaNode[], moved: SchemaNode): string[] {
  return placesOn([node('page', 'page', { children: nodes })], moved);
}

function placesOn(pages: SchemaNode[], moved: SchemaNode): string[] {
  return destinationsOf(pages, moved, limits).map(({ parent, after }) =>
    after ? `after ${after.id}` : `in ${parent.id}`,
  );
}

describe('where a node can be moved', () => {
  const name = node('name', 'text');
  const age = node('age', 'integer');
  const notes = node('notes', 'text');

  test('is first in what holds nodes, or after any node, in the order of the page', () => {
    expect(places([name, section('contact', age), notes], notes)).toEqual([
      'in page',
      'after name',
      'in contact',
      'after age',
    ]);
  });

  test('leaves out where it already is', () => {
    expect(places([name, age, notes], name)).toEqual(['after age', 'after notes']);
    expect(places([name, age, notes], age)).toEqual(['in page', 'after notes']);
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

    expect(places(nodes, nested)).toEqual(['in page', 'in one', 'after two']);
    expect(places([...nodes, section('flat')], section('flat'))).toEqual([
      'in page',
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

  test('is on any page, with the depth counted anew on each', () => {
    const deep = section('one', section('two', section('three')));
    const pages = [node('contact', 'page', { children: [name, age] }), node('work', 'page'), node('review', 'page')];

    expect(placesOn(pages, age)).toEqual(['in contact', 'in work', 'in review']);
    expect(placesOn([...pages, node('last', 'page', { children: [deep] })], deep)).toEqual([
      'in contact',
      'after name',
      'after age',
      'in work',
      'in review',
    ]);
  });

  test('is in a field set for what holds nothing only', () => {
    const address = fieldSet('address', age);
    const nodes = [section('one', section('two', section('three'))), address, name, section('empty')];

    expect(places(nodes, name)).toContain('in address');
    expect(places(nodes, nodes[3]!)).not.toContain('in address');
    expect(places([...nodes, fieldSet('bank')], fieldSet('bank'))).not.toContain('in address');
    // It isn't one of the sections, whose depth it leaves alone.
    expect(places(nodes, address)).toContain('in three');
  });

  test('counts the depth anew in a repetition', () => {
    const children = repetition('children', section('school'));
    const nodes = [section('one', section('two', section('three'))), children];
    const inRepetition = [repetition('rows', section('a'), section('b'))];

    expect(places(nodes, children)).toContain('in three');
    expect(places(inRepetition, inRepetition[0]!.children[0]!)).toEqual(['after b']);
  });
});
