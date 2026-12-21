import { useEffect, useRef } from 'react';

/**
 * Gives the focus, when an item of a list is removed along with the button that had it, to the item that took its
 * place, to the last one when there is none, or to what the list has left once it is empty. The first item of a list
 * gets it too, as what added it goes once there is one. The items are the first children of the element that gets the
 * ref, one for each of the keys, unless `heir` says what in it gets the focus.
 */
export function useRemovalFocus(keys: (string | number)[], heir?: string) {
  const list = useRef<HTMLDivElement>(null);
  const known = useRef(keys);

  useEffect(() => {
    const isFirst = known.current.length === 0 && keys.length > 0;
    const gone = known.current.findIndex((key) => !keys.includes(key));
    known.current = keys;

    const focus = (place: number) => {
      // The focus is nowhere once what had it is gone: anywhere else, it was not on what was removed.
      if (document.activeElement !== document.body) return;

      const item = heir ? null : list.current?.children[place];
      (item ?? list.current)?.querySelector<HTMLElement>(heir ?? 'input, button:not([disabled])')?.focus();
    };

    if (gone !== -1) focus(Math.min(gone, keys.length - 1));
    if (isFirst) onceDialogsClose(() => focus(0));
  });

  return list;
}

/** Waits for the dialog that has the focus, if any, to be closed: it first gives it back to what opened it. */
function onceDialogsClose(then: () => void) {
  requestAnimationFrame(() => {
    if (document.activeElement?.closest('[role=dialog]')) onceDialogsClose(then);
    else then();
  });
}
