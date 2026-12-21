import { useFormContext } from '@inertiajs/react';
import { useEffect, useEffectEvent, useRef, useState } from 'react';

/** How long the user has to stop typing for before the server is asked. */
const pause = 300;

interface LiveCheck {
  /** Whether the server has nothing against the value as it is now. */
  hasPassed: boolean;
  /** What the server has against it, whether it was asked as the user typed or refused the form. */
  error: string | undefined;
}

/**
 * Has the server check a field of the form around it once the user has stopped typing, by the rules it goes by when
 * the form is sent. The route of the form has to be precognitive. The field has to show the error itself: React Aria
 * puts away those of the form when the field loses the focus.
 */
export function useLiveCheck(name: string, value: string, isReady = value !== ''): LiveCheck {
  const form = useFormContext<Record<string, string>>();
  const [passed, setPassed] = useState<string>();
  // The value that needs no check as long as it stays: the one the form came with, or was last sent with.
  const settled = useRef<string | undefined>(value);
  const isSending = form?.processing ?? false;
  const wasSending = useRef(false);
  const error = form?.errors[name];

  const check = useEffectEvent((signal: AbortSignal) => {
    form?.validate({ only: [name], signal, onPrecognitionSuccess: () => setPassed(value) });
  });

  useEffect(() => {
    // Sending the form tells as much as a check would, and more: a check that came after would hide it.
    if (isSending && !wasSending.current) settled.current = value;
    wasSending.current = isSending;
    // What is typed meanwhile wasn't sent: it is checked once the form comes back.
    if (isSending || value === settled.current) return;

    settled.current = undefined;

    if (!isReady) return;

    const controller = new AbortController();
    const timer = setTimeout(() => check(controller.signal), pause);

    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [value, isReady, isSending]);

  return { hasPassed: passed === value && error === undefined, error };
}
