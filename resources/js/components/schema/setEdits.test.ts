import { describe, expect, test } from 'vite-plus/test';

import {
  changedOptionsOf,
  hasSetEdits,
  noSetEdits,
  refusalsOutOfSight,
  withOption,
  withRemoved,
  writtenOf,
} from './setEdits';

const paris = { id: 'paris', label: 'Paris', value: '75' };
const lyon = { id: 'lyon', label: 'Lyon', value: null };

describe('the edits to the options of an option set', () => {
  test('show an option as it was typed, over what the set has', () => {
    const edits = withOption(noSetEdits, lyon, { value: '69' });

    expect(writtenOf(edits, lyon)).toEqual({ label: 'Lyon', value: '69' });
    expect(writtenOf(edits, paris)).toEqual({ label: 'Paris', value: '75' });
  });

  test('forget an option that is written back as the set has it', () => {
    const renamed = withOption(noSetEdits, lyon, { label: 'Lyons' });

    expect(hasSetEdits(renamed)).toBe(true);
    expect(withOption(renamed, lyon, { label: 'Lyon' })).toEqual(noSetEdits);
  });

  test('keep the options in the order they were first changed in', () => {
    let edits = withOption(noSetEdits, paris, { label: 'Paname' });
    edits = withOption(edits, lyon, { label: 'Lyons' });
    edits = withOption(edits, paris, { value: '' });

    expect(changedOptionsOf(edits)).toEqual([
      { id: 'paris', label: 'Paname', value: '' },
      { id: 'lyon', label: 'Lyons', value: '' },
    ]);
  });

  test('tell what is refused of those that are not shown, by what the set calls them', () => {
    const edits = withOption(withOption(noSetEdits, paris, { label: '' }), lyon, { value: 'a'.repeat(201) });
    const errors = {
      label: 'The label is too long.',
      'changed_options.0.label': 'The label is required.',
      'changed_options.1.value': 'The value is too long.',
    };

    expect(refusalsOutOfSight(edits, errors, [])).toEqual([
      { label: 'Paris', message: 'The label is required.' },
      { label: 'Lyon', message: 'The value is too long.' },
    ]);
    expect(refusalsOutOfSight(edits, errors, [paris])).toEqual([{ label: 'Lyon', message: 'The value is too long.' }]);
  });

  test('leave out what was typed of an option that is removed, until it is kept again', () => {
    const renamed = withOption(noSetEdits, paris, { label: 'Paname' });
    const removed = withRemoved(renamed, 'paris', true);

    expect(changedOptionsOf(removed)).toEqual([]);
    expect(removed.removed).toEqual(['paris']);
    expect(hasSetEdits(removed)).toBe(true);
    expect(withRemoved(removed, 'paris', false)).toEqual(renamed);
  });
});
