import type { I18n, MessageDescriptor } from '@lingui/core';
import { msg } from '@lingui/core/macro';

/** What a number is counted in. */
export type Unit =
  | 'mm'
  | 'cm'
  | 'm'
  | 'km'
  | 'g'
  | 'kg'
  | 't'
  | 'minute'
  | 'hour'
  | 'day'
  | 'week'
  | 'month'
  | 'year'
  | 'm2'
  | 'ha'
  | 'km2'
  | 'l'
  | 'm3'
  | 'percent';

/** What a unit measures. A time counted in months or years is none counted in days. */
export type Dimension = 'length' | 'mass' | 'duration' | 'calendar_duration' | 'area' | 'volume' | 'percent';

/**
 * A unit as the server tells it: what it measures, and how many of the smallest unit of its dimension it is worth.
 * What is counted in a unit can be counted in the others of its dimension.
 */
export interface UnitRatio {
  unit: Unit;
  dimension: Dimension;
  ratio: number;
}

interface UnitDisplay {
  /** What it is called where one is picked. */
  name: MessageDescriptor;
  /** What follows a number counted in it: a symbol, which every language shares, or a word. */
  symbol: string | MessageDescriptor;
  /** How a number counted in it is written, where that is up to the language, as `3 hours` is. */
  format?: Intl.NumberFormatOptions;
}

const spelled = (unit: string): Intl.NumberFormatOptions => ({ style: 'unit', unit, unitDisplay: 'long' });

const units: Record<Unit, UnitDisplay> = {
  mm: {
    name: msg({ comment: 'Unit of length a number field of a form can be given', message: 'Millimetres' }),
    symbol: 'mm',
  },
  cm: {
    name: msg({ comment: 'Unit of length a number field of a form can be given', message: 'Centimetres' }),
    symbol: 'cm',
  },
  m: { name: msg({ comment: 'Unit of length a number field of a form can be given', message: 'Metres' }), symbol: 'm' },
  km: {
    name: msg({ comment: 'Unit of length a number field of a form can be given', message: 'Kilometres' }),
    symbol: 'km',
  },
  g: { name: msg({ comment: 'Unit of mass a number field of a form can be given', message: 'Grams' }), symbol: 'g' },
  kg: {
    name: msg({ comment: 'Unit of mass a number field of a form can be given', message: 'Kilograms' }),
    symbol: 'kg',
  },
  t: {
    name: msg({ comment: 'Unit of mass a number field of a form can be given: 1,000 kilograms', message: 'Tonnes' }),
    symbol: 't',
  },
  minute: {
    name: msg({ comment: 'Unit of time a number field of a form can be given', message: 'Minutes' }),
    symbol: msg({ comment: 'Unit of time, after the field for a number counted in it', message: 'minutes' }),
    format: spelled('minute'),
  },
  hour: {
    name: msg({ comment: 'Unit of time a number field of a form can be given', message: 'Hours' }),
    symbol: msg({ comment: 'Unit of time, after the field for a number counted in it', message: 'hours' }),
    format: spelled('hour'),
  },
  day: {
    name: msg({ comment: 'Unit of time a number field of a form can be given', message: 'Days' }),
    symbol: msg({ comment: 'Unit of time, after the field for a number counted in it', message: 'days' }),
    format: spelled('day'),
  },
  week: {
    name: msg({ comment: 'Unit of time a number field of a form can be given', message: 'Weeks' }),
    symbol: msg({ comment: 'Unit of time, after the field for a number counted in it', message: 'weeks' }),
    format: spelled('week'),
  },
  month: {
    name: msg({ comment: 'Unit of time a number field of a form can be given', message: 'Months' }),
    symbol: msg({ comment: 'Unit of time, after the field for a number counted in it', message: 'months' }),
    format: spelled('month'),
  },
  year: {
    name: msg({ comment: 'Unit of time a number field of a form can be given', message: 'Years' }),
    symbol: msg({ comment: 'Unit of time, after the field for a number counted in it', message: 'years' }),
    format: spelled('year'),
  },
  m2: {
    name: msg({ comment: 'Unit of area a number field of a form can be given', message: 'Square metres' }),
    symbol: 'm²',
  },
  ha: {
    name: msg({ comment: 'Unit of area a number field of a form can be given', message: 'Hectares' }),
    symbol: 'ha',
  },
  km2: {
    name: msg({ comment: 'Unit of area a number field of a form can be given', message: 'Square kilometres' }),
    symbol: 'km²',
  },
  l: { name: msg({ comment: 'Unit of volume a number field of a form can be given', message: 'Litres' }), symbol: 'L' },
  m3: {
    name: msg({ comment: 'Unit of volume a number field of a form can be given', message: 'Cubic metres' }),
    symbol: 'm³',
  },
  percent: {
    name: msg({
      comment: 'Unit a number field of a form can be given: its answers are percentages',
      message: 'Percent',
    }),
    symbol: '%',
    format: { style: 'unit', unit: 'percent' },
  },
};

/** What the units of a dimension are listed under, where one is picked. */
export const dimensions: Record<Dimension, MessageDescriptor> = {
  length: msg({
    comment: 'Heading above the units of length, in the list of units of a number field',
    message: 'Length',
  }),
  mass: msg({ comment: 'Heading above the units of mass, in the list of units of a number field', message: 'Mass' }),
  duration: msg({
    comment: 'Heading above the units of time from minutes to weeks, in the list of units of a number field',
    message: 'Duration',
  }),
  calendar_duration: msg({
    comment:
      'Heading above months and years, in the list of units of a number field: they are apart from the shorter units of time, as a month has no set number of days',
    message: 'Calendar duration',
  }),
  area: msg({ comment: 'Heading above the units of area, in the list of units of a number field', message: 'Area' }),
  volume: msg({
    comment: 'Heading above the units of volume, in the list of units of a number field',
    message: 'Volume',
  }),
  percent: msg({
    comment: 'Heading above the percent unit, in the list of units of a number field',
    message: 'Proportion',
  }),
};

/** What follows a number counted in the unit: `cm`, `hours`. */
export function symbolOf(i18n: I18n, unit: Unit): string {
  const { symbol } = units[unit];

  return typeof symbol === 'string' ? symbol : i18n._(symbol);
}

/** The unit as it is picked: by its name, and its symbol when it has one, as in `Centimetres (cm)`. */
export function nameOf(i18n: I18n, unit: Unit): string {
  const { name, symbol } = units[unit];

  return typeof symbol === 'string' ? `${i18n._(name)} (${symbol})` : i18n._(name);
}

/** A number as it is read, counted in its unit when it has one: `12 cm`, `3 hours`, `50%`. */
export function quantity(i18n: I18n, value: number, unit: Unit | null): string {
  if (unit === null) return i18n.number(value);

  const { format } = units[unit];

  // A symbol is set apart from its number by a space that doesn't break.
  return format ? i18n.number(value, format) : `${i18n.number(value)} ${symbolOf(i18n, unit)}`;
}

/**
 * A bound counted in another unit of its dimension. It comes with `precision` decimals at most and keeps `decimals`
 * of them, within the range it was in: a minimum is rounded up, and a maximum down. It is worked out in whole
 * numbers, which the ratios are and the bound is once counted in its last decimal: 0.07 m is 7 cm, where 0.07 × 100
 * is not quite.
 */
export function convert(
  bound: number,
  from: UnitRatio,
  to: UnitRatio,
  { precision, decimals, round }: { precision: number; decimals: number; round: 'up' | 'down' },
): number {
  if (!Number.isFinite(bound)) return bound;

  const counted = BigInt(Math.round(bound * 10 ** precision)) * BigInt(from.ratio);
  // What the last decimal it keeps is worth.
  const step = BigInt(to.ratio) * 10n ** BigInt(precision - decimals);
  const steps = round === 'up' ? -floored(-counted, step) : floored(counted, step);

  return Number(steps) / 10 ** decimals;
}

/** How many times the divisor, which is above zero, goes into the number, rounded down. */
function floored(number: bigint, divisor: bigint): bigint {
  const quotient = number / divisor;

  return number % divisor < 0n ? quotient - 1n : quotient;
}
