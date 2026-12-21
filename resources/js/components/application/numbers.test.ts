import { describe, expect, test } from 'vite-plus/test';

import { node } from '../schema/testFixtures';
import type { SchemaNode } from '../schema/types';
import type { Answers } from './answers';
import { shownNumbers } from './numbers';
import { hiddenBy } from './visibility';

const section = (id: string, children: SchemaNode[] = [], extra: Partial<SchemaNode> = {}) =>
  node(id, 'section', { children, ...extra });

function numbersOf(pages: SchemaNode[], answers: Answers) {
  return Object.fromEntries(shownNumbers(pages, answers, hiddenBy(pages, answers)));
}

describe('the numbers of the sections of an application', () => {
  test('leave no gap for the sections and the pages the answers hide', () => {
    const condition: SchemaNode['condition'] = ['=', 'node:member', true];
    const pages = [
      node('first', 'page', {
        children: [
          node('member', 'boolean'),
          section('membership', [section('card')], { condition }),
          section('contact'),
        ],
      }),
      node('second', 'page', { condition, children: [section('benefits')] }),
      node('third', 'page', { children: [section('project', [section('budget')])] }),
    ];

    expect(numbersOf(pages, { values: {}, rows: {} })).toEqual({ contact: '1.', project: '2.', budget: '2.1.' });
    expect(numbersOf(pages, { values: { member: { type: 'boolean', value: true } }, rows: {} })).toEqual({
      membership: '1.',
      card: '1.1.',
      contact: '2.',
      benefits: '3.',
      project: '4.',
      budget: '4.1.',
    });
  });

  test('start again in each row of a repetition, by what the row shows', () => {
    const children = node('children', 'repetition', {
      children: [
        node('pupil', 'boolean'),
        section('school', [], { condition: ['=', 'node:pupil', true] }),
        section('health'),
      ],
    });
    const pages = [node('page', 'page', { children: [section('family', [children]), section('project')] })];
    const rows = {
      children: [
        { key: 'rbbb', position: 'a0' },
        { key: 'rccc', position: 'a1' },
      ],
    };

    expect(numbersOf(pages, { values: { 'pupil:rccc': { type: 'boolean', value: true } }, rows })).toEqual({
      family: '1.',
      project: '2.',
      'health:rbbb': '1.',
      'school:rccc': '1.',
      'health:rccc': '2.',
    });
  });
});
