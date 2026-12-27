import { useSyncExternalStore } from 'react';

/**
 * Which of the sections, repetitions and field sets of a form are folded, for as long as the form is being built: a card that goes
 * with its page, or to another place, comes back as it was. Each card only follows its own, for the others not to be
 * drawn again.
 */
export interface Folding {
  has: (id: string) => boolean;
  fold: (id: string) => void;
  unfold: (...ids: string[]) => void;
  /** Calls the listener whenever something is folded or unfolded, until what it returns is called. */
  subscribe: (listener: () => void) => () => void;
}

export function createFolding(): Folding {
  const folded = new Set<string>();
  const listeners = new Set<() => void>();
  const tell = () => listeners.forEach((listener) => listener());

  return {
    has: (id) => folded.has(id),
    fold: (id) => {
      folded.add(id);
      tell();
    },
    unfold: (...ids) => {
      ids.forEach((id) => folded.delete(id));
      tell();
    },
    subscribe: (listener) => {
      listeners.add(listener);

      return () => listeners.delete(listener);
    },
  };
}

/** Whether the node is folded. */
export function useFolded({ subscribe, has }: Folding, id: string): boolean {
  const isFolded = () => has(id);

  return useSyncExternalStore(subscribe, isFolded, isFolded);
}
