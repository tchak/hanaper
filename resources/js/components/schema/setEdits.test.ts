import { describe, expect, test } from 'vite-plus/test';

import { changedOptionsOf, hasSetEdits, noSetEdits, withOption, withRemoved, writtenOf } from './setEdits';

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

  test('leave out what was typed of an option that is removed, until it is kept again', () => {
    const renamed = withOption(noSetEdits, paris, { label: 'Paname' });
    const removed = withRemoved(renamed, 'paris', true);

    expect(changedOptionsOf(removed)).toEqual([]);
    expect(removed.removed).toEqual(['paris']);
    expect(hasSetEdits(removed)).toBe(true);
    expect(withRemoved(removed, 'paris', false)).toEqual(renamed);
  });
});
