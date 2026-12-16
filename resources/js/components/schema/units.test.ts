import { describe, expect, test } from 'vite-plus/test';

import { ratios } from './testFixtures';
import { convert, type Unit } from './units';

function ratioOf(unit: Unit) {
  const ratio = ratios.find((ratio) => ratio.unit === unit);
  if (!ratio) throw new Error(`No ratio for ${unit}`);

  return ratio;
}

function converted(bound: number, from: Unit, to: Unit, round: 'up' | 'down', decimals = 0) {
  return convert(bound, ratioOf(from), ratioOf(to), { precision: 3, decimals, round });
}

describe('convert', () => {
  test('counts a bound in a smaller and in a larger unit', () => {
    expect(converted(2, 'm', 'cm', 'up')).toBe(200);
    expect(converted(120, 'minute', 'hour', 'down')).toBe(2);
  });

  test('is exact where floating point is not', () => {
    // 0.07 × 100 is 7.000000000000001, which would round up to 8.
    expect(converted(0.07, 'm', 'cm', 'up')).toBe(7);
  });

  test('keeps within the range the bounds had', () => {
    expect(converted(150, 'cm', 'm', 'up')).toBe(2);
    expect(converted(150, 'cm', 'm', 'down')).toBe(1);
  });

  test('keeps within the range below zero too', () => {
    expect(converted(-150, 'cm', 'm', 'up')).toBe(-1);
    expect(converted(-150, 'cm', 'm', 'down')).toBe(-2);
  });

  test('keeps the decimals it is asked for', () => {
    expect(converted(1, 'minute', 'hour', 'down', 3)).toBe(0.016);
    expect(converted(1, 'minute', 'hour', 'up', 3)).toBe(0.017);
  });

  test('leaves what is not finite as it is', () => {
    expect(converted(Infinity, 'm', 'cm', 'up')).toBe(Infinity);
  });
});
