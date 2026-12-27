import { useEffect, useRef } from 'react';

/**
 * Keeps the focus on the two buttons that move an item, a node or an option, among those around it. Once it can go no further, the
 * button that took it there is disabled and loses the focus: it goes to the other one. `moved` is to be called with
 * each move, and `stayed` when it comes to nothing.
 */
export function useMoveFocus(previous: string | number | null, next: string | number | null) {
  const back = useRef<HTMLButtonElement>(null);
  const forth = useRef<HTMLButtonElement>(null);
  const wasMoved = useRef(false);
  const isFirst = previous === null;
  const isLast = next === null;

  useEffect(() => {
    if (!wasMoved.current) return;

    wasMoved.current = false;
    // A move can be a while on its way to the server: the focus stays wherever else the user took it meanwhile.
    const focused = document.activeElement;
    const isElsewhere =
      focused !== null && focused !== document.body && focused !== back.current && focused !== forth.current;
    if (isElsewhere) return;

    if (isFirst) forth.current?.focus();
    else if (isLast) back.current?.focus();
  }, [previous, isFirst, isLast]);

  function moved() {
    wasMoved.current = true;
  }

  function stayed() {
    wasMoved.current = false;
  }

  return { back, forth, moved, stayed };
}
