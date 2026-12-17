import { describe, expect, test } from 'vite-plus/test';

import { sectionNumbers } from './numbering';
import { node } from './testFixtures';
import type { SchemaNode } from './types';

const section = (id: string, ...children: SchemaNode[]) => node(id, 'section', { children });

describe('the numbers of the sections', () => {
  test('count the sections alone, under the number of the one that holds them', () => {
    const nodes = [
      node('name', 'text'),
      section('contact', section('address', section('abroad')), node('phone', 'text'), section('bank')),
      node('notes', 'text'),
      section('project', section('budget')),
    ];

    expect(Object.fromEntries(sectionNumbers(nodes))).toEqual({
      contact: '1.',
      address: '1.1.',
      abroad: '1.1.1.',
      bank: '1.2.',
      project: '2.',
      budget: '2.1.',
    });
  });

  test('follow from one page to the next', () => {
    const contact = node('contact', 'page', { children: [section('person', section('address')), section('bank')] });
    const work = node('work', 'page', { children: [section('job')] });

    expect(Object.fromEntries(sectionNumbers([contact, node('empty', 'page'), work]))).toEqual({
      person: '1.',
      address: '1.1.',
      bank: '2.',
      job: '3.',
    });
  });

  test('leave out the sections for the reviewers only, with what they hold', () => {
    const audience = 'reviewers';
    const review = node('review', 'section', { audience, children: [node('opinion', 'section', { audience })] });
    const nodes = [section('contact'), review, section('project', node('checks', 'section', { audience }))];

    expect(Object.fromEntries(sectionNumbers(nodes))).toEqual({ contact: '1.', project: '2.' });
  });

  test('start again in a repetition, and go on after it', () => {
    const children = node('children', 'repetition', { children: [section('school'), section('health')] });
    const nodes = [section('family', section('parents'), children, section('others')), section('project')];

    expect(Object.fromEntries(sectionNumbers(nodes))).toEqual({
      family: '1.',
      parents: '1.1.',
      school: '1.',
      health: '2.',
      others: '1.2.',
      project: '2.',
    });
  });
});
