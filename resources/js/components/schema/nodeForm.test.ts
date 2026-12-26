import { resetLocalTimeZone, setLocalTimeZone } from '@internationalized/date';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vite-plus/test';

import {
  allows,
  countedIn,
  type DrawerTarget,
  forAudience,
  initialData,
  nextKey,
  type NodeFormData,
  payloadOf,
  pickableFamilies,
  pickableUnits,
  retyped,
  staleFields,
  tabOf,
  typeBeforeText,
  withBounds,
} from './nodeForm';
import { limits, node, ratios } from './testFixtures';
import type { NodeType, SchemaNode } from './types';

function adding(type: NodeType): DrawerTarget {
  return { mode: 'add', type, parent: null, after: null, lock: null };
}

function editing(type: NodeType, properties: Partial<SchemaNode> = {}): DrawerTarget & { mode: 'edit' } {
  return {
    mode: 'edit',
    node: node('it', type, properties),
    retypes: [],
    published: null,
    publishedUnit: null,
    publishedOptions: [],
    publishedFills: [],
    optionSet: null,
    lock: null,
  };
}

function data(type: NodeType, changes: Partial<NodeFormData> = {}): NodeFormData {
  return { ...initialData(adding(type)), ...changes };
}

describe('forAudience', () => {
  test('makes a new field required as fields for the audience are by default', () => {
    const target = adding('text');
    const forReviewers = forAudience(initialData(target), 'reviewers', target);

    expect(forReviewers).toMatchObject({ audience: 'reviewers', required: false });
    expect(forAudience(forReviewers, 'everyone', target).required).toBe(true);
  });

  test('leaves whether a field that exists is required', () => {
    const target = editing('text', { required: false });

    expect(forAudience(initialData(target), 'everyone', target).required).toBe(false);
  });
});

describe('initialData', () => {
  test('starts a new choice with an option to fill in, and no other type', () => {
    expect(initialData(adding('choice')).options).toEqual([{ key: 0, id: null, label: '', value: '', cells: {} }]);
    expect(initialData(adding('text')).options).toEqual([]);
  });

  test('tells the bounds of a number from those of a date', () => {
    expect(initialData(editing('integer', { min: 0, max: null }))).toMatchObject({
      bounded: true,
      min: 0,
      max: null,
      earliest: null,
      latest: null,
    });
    expect(initialData(editing('date', { min: null, max: '2024-05-10' }))).toMatchObject({
      bounded: true,
      min: null,
      max: null,
      earliest: null,
      latest: '2024-05-10',
    });
  });

  test('makes a new field required when applicants fill it in', () => {
    expect(initialData(adding('text')).required).toBe(true);
    expect(initialData({ ...adding('text'), lock: 'parent' }).required).toBe(false);
    expect(initialData(adding('boolean')).required).toBe(false);
    expect(initialData(editing('text', { required: false })).required).toBe(false);
  });

  test('is for the reviewers when the node has to be', () => {
    expect(initialData({ ...adding('text'), lock: 'parent' }).audience).toBe('reviewers');
  });

  test('goes back to the unit a number turned into a text was published with', () => {
    expect(initialData({ ...editing('text'), publishedUnit: 'cm' }).unit).toBe('cm');
  });

  test('goes back to the options a choice turned into a text was published with', () => {
    const publishedOptions = [{ id: 'fr', label: 'France', value: null }];
    const target = { ...editing('text'), publishedOptions };

    expect(payloadOf(retyped(initialData(target), 'choice'), target).options).toEqual([
      { id: 'fr', label: 'France', value: '' },
    ]);

    // One that is still a choice has the options it has by now.
    const choice = editing('choice', { options: { source: 'inline', items: [] } });

    expect(initialData({ ...choice, publishedOptions }).options).toEqual([]);
  });
});

describe('payloadOf', () => {
  test('asks nothing of a read-only field, for as long as it is one', () => {
    const target = editing('integer', { required: true, positive: true, min: 1, max: 9 });
    const readOnly = { ...initialData(target), read_only: true };

    expect(payloadOf(readOnly, target)).toMatchObject({
      read_only: true,
      required: false,
      positive: false,
      min: null,
      max: null,
    });

    // One for the reviewers, or with options, is filled in by hand.
    const rules = { read_only: false, required: true };
    expect(payloadOf({ ...readOnly, audience: 'reviewers' }, target)).toMatchObject({ ...rules, min: 1, max: 9 });
    expect(payloadOf(retyped(readOnly, 'choice'), target)).toMatchObject(rules);
  });

  test('sends the condition only once it was changed', () => {
    const target = editing('text', { condition: ['and', ['>=', 'node:age', 18]] });
    const untouched = initialData(target);

    expect(payloadOf(untouched, target)).not.toHaveProperty('condition');
    expect(payloadOf({ ...untouched, condition: { ...untouched.condition, enabled: false } }, target)).toHaveProperty(
      'condition',
      null,
    );
  });

  test('leaves the options of a choice to the option set that keeps them', () => {
    const target = {
      ...editing('choice', { options: { source: 'option_set', option_set_id: 'towns', version: 1 } }),
      optionSet: { count: 101, first: ['Paris'] },
    };
    // A node that is no longer a choice goes back to the set it was published with, once it is one again.
    const former = { ...editing('text'), optionSet: { count: 101, first: ['Paris'] } };

    expect(payloadOf(initialData(target), target)).not.toHaveProperty('options');
    expect(payloadOf(retyped(initialData(former), 'choice'), former)).not.toHaveProperty('options');
  });

  test('sends what changed of the options an option set keeps, unless a list was imported', () => {
    const target = {
      ...editing('choice', { options: { source: 'option_set', option_set_id: 'towns', version: 1 } }),
      optionSet: { count: 101, first: ['Paris'] },
    };
    const set_edits = {
      changed: {
        paris: { option: { id: 'paris', label: 'Paris', value: null }, written: { label: 'Paname', value: '' } },
      },
      removed: ['lyon'],
    };
    const form = { ...initialData(target), set_edits };
    const staged = {
      id: 'villages',
      count: 1,
      first: ['Giverny'],
      replace: { kept: 0, added: 1, removed: 101 },
      add: { added: 1, skipped: 0 },
      fills: [],
    };

    expect(payloadOf(initialData(target), target)).not.toHaveProperty('changed_options');
    expect(payloadOf(initialData(target), target)).not.toHaveProperty('removed_options');
    expect(payloadOf(form, target)).toMatchObject({
      changed_options: [{ id: 'paris', label: 'Paname', value: '' }],
      removed_options: ['lyon'],
    });
    expect(payloadOf(form, target)).not.toHaveProperty('set_edits');
    expect(payloadOf({ ...form, import: staged }, target)).not.toHaveProperty('changed_options');
    // What the server refuses of them is shown with the options.
    expect(tabOf('changed_options.0.label')).toBe('options');
  });

  test('sends the list that was imported, in place of the options that were left blank', () => {
    const staged = {
      id: 'towns',
      count: 2,
      first: ['Paris', 'Lyon'],
      replace: { kept: 0, added: 2, removed: 0 },
      add: { added: 2, skipped: 0 },
      fills: [],
    };
    const form = { ...initialData(adding('choice')), import: staged, import_mode: 'add' as const };
    const filled = { key: 1, id: null, label: 'Nice', value: '', cells: {} };

    expect(payloadOf(form, adding('choice'))).toMatchObject({ options: [], import: 'towns', import_mode: 'add' });
    expect(payloadOf({ ...form, options: [...form.options, filled] }, adding('choice')).options).toEqual([
      { label: 'Nice', value: '' },
    ]);
    // What is no longer a choice takes no options.
    expect(payloadOf({ ...form, kind: 'text' }, adding('choice'))).not.toHaveProperty('import');
  });

  test('sends what the options fill in, by the fields that are left and those that are added', () => {
    const cells = { notes: 'By the river', since: '1850-03-01' };
    const target = editing('choice', {
      options: {
        source: 'inline',
        items: [{ id: 'paris', label: 'Paris', value: null, cells }],
        fills: ['notes', 'since'].map((node) => ({ node, column: null })),
      },
    });
    const form = { ...initialData(target), removed_fills: ['since'], added_fills: ['region'] };

    expect(payloadOf(form, target)).toMatchObject({ fills: ['notes', 'region'], options: [{ id: 'paris', cells }] });
    expect(payloadOf(form, target)).not.toHaveProperty('added_fills');
    // A choice of several options fills in nothing.
    expect(payloadOf({ ...form, kind: 'choice_list' }, target)).not.toHaveProperty('fills');
  });

  test('sends the id of the options that have one, and none of what is only for the form', () => {
    const target = editing('choice', {
      options: { source: 'inline', items: [{ id: 'fr', label: 'France', value: null }] },
    });
    const form = initialData(target);
    const payload = payloadOf(
      { ...form, options: [...form.options, { key: 1, id: null, label: 'Spain', value: 'ES', cells: {} }] },
      target,
    );

    expect(payload.options).toEqual([
      { id: 'fr', label: 'France', value: '' },
      { label: 'Spain', value: 'ES' },
    ]);
    expect(payload).not.toHaveProperty('bounded');
  });

  test('sends no options once the field is no longer a choice', () => {
    const target = editing('text');
    const tried = retyped(retyped(initialData(target), 'choice'), 'text');

    expect(payloadOf(tried, target)).not.toHaveProperty('options');
  });
});

describe('allows', () => {
  test('gives a new node any type, and another its own and those the server allows', () => {
    const target = { ...editing('integer'), retypes: ['float' as const] };

    expect(allows(adding('text'), 'date')).toBe(true);
    expect(allows(target, 'integer')).toBe(true);
    expect(allows(target, 'float')).toBe(true);
    expect(allows(target, 'date')).toBe(false);
  });
});

describe('what a field can become', () => {
  const bases = (target: DrawerTarget, kind: NodeType) => pickableFamilies(target, kind).map(({ base }) => base);

  test('is one of the families the server allows, until it is published', () => {
    const target = { ...editing('float'), retypes: ['text' as const, 'date' as const] };

    expect(bases(target, 'float')).toEqual(['text', 'integer', 'date']);
    expect(bases({ ...target, published: 'float' }, 'float')).toEqual([]);
    expect(bases(adding('float'), 'float')).toEqual([]);
  });

  test('is a text once it is published, and back to what it was until that is too', () => {
    const published = { ...editing('float'), published: 'integer' as const, retypes: ['text' as const] };

    expect(typeBeforeText(published)).toBe('float');
    expect(typeBeforeText({ ...published, node: node('it', 'text_long') })).toBe('integer');
    expect(typeBeforeText({ ...published, retypes: [] })).toBeNull();
    expect(typeBeforeText({ ...published, published: null })).toBeNull();
    expect(typeBeforeText({ ...editing('text_long'), published: 'text', retypes: ['text'] })).toBeNull();
  });

  test('is counted in any unit or none, unless it was published with one', () => {
    const published = pickableUnits({ ...editing('integer'), publishedUnit: 'cm' }, ratios);

    expect(published.units.map(({ unit }) => unit)).toEqual(['mm', 'cm', 'm']);
    expect(published.isOptional).toBe(false);
    expect(pickableUnits(editing('integer'), ratios)).toEqual({ units: ratios, isOptional: true });
  });
});

describe('retyped', () => {
  beforeEach(() => {
    vi.useFakeTimers({ now: new Date('2024-05-10T14:30:45Z') });
    setLocalTimeZone('Europe/Paris');
  });

  afterEach(() => {
    vi.useRealTimers();
    resetLocalTimeZone();
  });

  test('keeps a whole number within the bounds the decimal one had', () => {
    const number = data('float', { bounded: true, min: 0.5, max: 9.5 });

    expect(retyped(number, 'integer')).toMatchObject({ kind: 'integer', bounded: true, min: 1, max: 9 });
  });

  test('spans the days of a date once it has a time, and keeps them once it has none', () => {
    const date = data('date', { bounded: true, earliest: '2024-05-01', latest: '2024-05-31' });
    const datetime = retyped(date, 'datetime');

    expect(datetime).toMatchObject({ earliest: '2024-05-01T00:00:00', latest: '2024-05-31T23:59:00' });
    expect(retyped(datetime, 'date')).toMatchObject({ earliest: '2024-05-01', latest: '2024-05-31' });
  });

  test('spans the days of a date in the past no further than now', () => {
    const date = data('date', { bounded: true, past: true, latest: '2024-05-10' });

    expect(retyped(date, 'datetime').latest).toBe('2024-05-10T16:30:00');
  });

  test('casts the bounds that went through a type without any', () => {
    const number = data('float', { bounded: true, min: 0.5, max: 9.5 });
    const datetime = data('datetime', {
      bounded: true,
      earliest: '2024-05-01T10:00:00',
      latest: '2024-05-31T12:00:00',
    });

    expect(retyped(retyped(number, 'text'), 'integer')).toMatchObject({ min: 1, max: 9 });
    expect(retyped(retyped(datetime, 'text'), 'date')).toMatchObject({ earliest: '2024-05-01', latest: '2024-05-31' });
    expect(retyped(retyped(datetime, 'text'), 'datetime')).toMatchObject({
      earliest: '2024-05-01T10:00:00',
      latest: '2024-05-31T12:00:00',
    });
  });

  test('keeps a range that is being filled in open between numbers, and closes it otherwise', () => {
    const number = data('integer', { bounded: true });

    expect(retyped(number, 'float').bounded).toBe(true);
    expect(retyped(number, 'date').bounded).toBe(false);
  });

  test('opens the range of a number that comes back with its bounds', () => {
    const text = retyped(data('integer', { bounded: true, min: 1 }), 'text');

    expect(text.bounded).toBe(false);
    expect(retyped(text, 'integer')).toMatchObject({ bounded: true, min: 1 });
  });

  test('gives a choice an option to fill in, unless it has some', () => {
    const options = [{ key: 4, id: 'fr', label: 'France', value: '', cells: {} }];

    expect(retyped(data('text'), 'choice').options).toHaveLength(1);
    expect(retyped(data('choice', { options }), 'choice_list').options).toBe(options);
  });
});

test('the decimals of the bounds come back with those of the number, unless the bounds were changed', () => {
  const number = data('float', { bounded: true, min: 0.5, max: 9.5 });
  const whole = retyped(number, 'integer');

  expect(retyped(whole, 'float')).toMatchObject({ min: 0.5, max: 9.5 });
  expect(retyped({ ...whole, min: 2 }, 'float')).toMatchObject({ min: 2, max: 9 });
});

describe('countedIn', () => {
  test('counts the bounds in a unit of the same dimension, within the range they were in', () => {
    const number = data('integer', { unit: 'cm', min: 150, max: 250 });

    expect(countedIn(number, 'm', ratios, limits)).toMatchObject({ unit: 'm', min: 2, max: 2 });
    expect(countedIn({ ...number, kind: 'float' }, 'm', ratios, limits)).toMatchObject({ min: 1.5, max: 2.5 });
  });

  test('gives the bounds back in the unit they were in, unless they were changed', () => {
    const number = data('integer', { unit: 'cm', min: 150, max: 250 });
    const metres = countedIn(number, 'm', ratios, limits);

    expect(countedIn(metres, 'cm', ratios, limits)).toMatchObject({ unit: 'cm', min: 150, max: 250 });
    expect(countedIn({ ...metres, max: 3 }, 'cm', ratios, limits)).toMatchObject({ min: 200, max: 300 });
  });

  test('leaves a bound that is not set out', () => {
    expect(countedIn(data('integer', { unit: 'm', min: 1 }), 'cm', ratios, limits)).toMatchObject({
      min: 100,
      max: null,
    });
  });

  test('leaves the bounds as they are in a unit they do not convert to', () => {
    const number = data('integer', { unit: 'hour', min: 1, max: 2 });

    expect(countedIn(number, 'month', ratios, limits)).toMatchObject({ unit: 'month', min: 1, max: 2 });
    expect(countedIn(number, null, ratios, limits)).toMatchObject({ unit: null, min: 1, max: 2 });
  });
});

test('withBounds empties the bounds that are turned off', () => {
  const number = data('integer', { bounded: true, min: 1, max: 2 });

  expect(withBounds(number, false)).toMatchObject({ bounded: false, min: null, max: null });
  expect(withBounds(number, true)).toEqual(number);
});

test('tabOf finds the tab of an error by the field it is about', () => {
  expect(tabOf('options.0.label')).toBe('options');
  expect(tabOf('import')).toBe('options');
  expect(tabOf('fills')).toBe('options');
  expect(tabOf('condition')).toBe('condition');
  expect(tabOf('condition.1')).toBe('condition');
  expect(tabOf('max_length')).toBe('general');
});

test('staleFields finds what was said of the item that was edited, or of all of them', () => {
  const fields = ['label', 'options', 'options.0.label', 'options.1.label', 'options.10.label', 'condition.1'];

  expect(staleFields(fields, 'options', 1)).toEqual(['options', 'options.1.label']);
  expect(staleFields(fields, 'options')).toEqual(['options', 'options.0.label', 'options.1.label', 'options.10.label']);
  expect(staleFields(fields, 'condition', 1)).toEqual(['condition.1']);
});

test('nextKey gives a row a key no other has', () => {
  expect(nextKey([])).toBe(0);
  expect(nextKey([{ key: 3 }, { key: 1 }])).toBe(4);
});
