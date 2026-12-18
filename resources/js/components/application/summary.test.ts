import { setupI18n } from '@lingui/core';
import { expect, test } from 'vite-plus/test';

import { writtenAnswer } from './summary';

const i18n = setupI18n({ locale: 'en-GB', messages: { 'en-GB': {} } });
const option = (label: string) => ({ id: label.toLowerCase(), label, value: null });

test('writes an answer out as it is read', () => {
  expect(writtenAnswer(i18n, {}, { type: 'text', value: 'Ada' })).toBe('Ada');
  expect(writtenAnswer(i18n, { unit: 'cm' }, { type: 'float', value: 1234.5 })).toBe('1,234.5\u00a0cm');
  expect(writtenAnswer(i18n, {}, { type: 'date', value: '2024-05-10' })).toBe('10 May 2024');
  expect(writtenAnswer(i18n, {}, { type: 'boolean', value: false })).toBe('No');
  expect(writtenAnswer(i18n, {}, { type: 'choice', value: option('Blue') })).toBe('Blue');
  expect(
    writtenAnswer(i18n, {}, { type: 'choice_list', value: [option('French'), option('English'), option('German')] }),
  ).toBe('French, English and German');
});

test('has nothing to write for a field left blank', () => {
  expect(writtenAnswer(i18n, {}, null)).toBeNull();
  expect(writtenAnswer(i18n, {}, { type: 'text', value: '  ' })).toBeNull();
  expect(writtenAnswer(i18n, {}, { type: 'choice_list', value: [] })).toBeNull();
});
