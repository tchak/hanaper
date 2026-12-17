import { useEffect, useRef } from 'react';

/**
 * Gives the focus, when an item of a list is removed along with the button that had it, to the item that took its
 * place, to the last one when there is none, or to what the list has left once it is empty. The items are the first
 * children of the element that gets the ref, one for each of the keys, unless `heir` says what in it gets the focus.
 */
export function useRemovalFocus(keys: (string | number)[], heir?: string) {
  const list = useRef<HTMLDivElement>(null);
  const known = useRef(keys);

  useEffect(() => {
    const gone = known.current.findIndex((key) => !keys.includes(key));
    known.current = keys;

    // The focus is nowhere once what had it is gone: anywhere else, it was not on what was removed.
    if (gone === -1 || document.activeElement !== document.body) return;

    const item = heir ? null : list.current?.children[Math.min(gone, keys.length - 1)];
    (item ?? list.current)?.querySelector<HTMLElement>(heir ?? 'input, button:not([disabled])')?.focus();
  });

  return list;
}
