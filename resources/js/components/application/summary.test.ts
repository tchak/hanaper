import { setupI18n } from '@lingui/core';
import { expect, test } from 'vite-plus/test';

import vectors from '../../../../tests/fixtures/written_answers.json';
import type { Unit } from '../schema/units';
import type { Shown } from './answers';
import { writtenAnswer } from './summary';

const i18n = setupI18n({ locale: 'en-GB', messages: { 'en-GB': {} } });

test.each(vectors.cases)('writes $name as the vectors have it', ({ unit, shown, written }) => {
  expect(writtenAnswer(i18n, { unit: unit as Unit | null }, shown as Shown | null)).toBe(written);
});
