import type { PressEvent } from 'react-aria-components';
import { flushSync } from 'react-dom';

/** The outline of what `actOnRow` leaves the focus on. */
export const landing = 'outline-offset-4 outline-focus focus-visible:outline-2';

/** What takes the focus in a field, whatever its type: of a group of radios, the one that Tab goes to. */
const focusable = ['input', 'textarea', 'button', '[role=spinbutton]']
  .map((element) => `${element}:not([tabindex="-1"], [type=hidden], [hidden])`)
  .join(', ');

/**
 * Whether the button was pressed without a pointer. Whoever did would be sent back to the top of the page once the
 * button goes; with a pointer, giving the focus to a field would open the keyboard of a phone.
 */
function isByKey({ pointerType }: PressEvent): boolean {
  return pointerType === 'keyboard' || pointerType === 'virtual';
}

/** Does what a button under a field is for, which takes the button away, and leaves the focus on the field. */
export function actOnField(event: PressEvent, act: () => void) {
  if (isByKey(event)) event.target.closest('[data-field]')?.querySelector<HTMLElement>(focusable)?.focus();

  act();
}

/**
 * Does what a button about an entry of a repetition is for, which takes the button away, and leaves the focus on the
 * entry or, when it is gone, on the repetition.
 */
export function actOnRow(event: PressEvent, row: string, act: () => void) {
  const repetition = event.target.closest<HTMLElement>('[data-repetition]');

  // The entry may only be there once it is done.
  flushSync(act);

  if (isByKey(event)) {
    (repetition?.querySelector<HTMLElement>(`[data-row="${CSS.escape(row)}"]`) ?? repetition)?.focus();
  }
}
