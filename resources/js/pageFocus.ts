import { router } from '@inertiajs/react';

/**
 * Focuses each page the user goes to, which its `<main>` names by its title: the link they followed is gone, and with
 * it the focus, so the keyboard would start again from the top of the page, and a screen reader would say nothing of
 * the new one. A page that focuses something itself, such as its first field, is left to it, and so is one that is
 * only shown otherwise, at the same path. Returns what stops it.
 */
export function focusPages(): () => void {
  let shown = location.pathname;

  return router.on('navigate', ({ detail: { page } }) => {
    const { pathname } = new URL(page.url, location.href);
    if (pathname === shown) return;

    shown = pathname;
    if (document.activeElement !== null && document.activeElement !== document.body) return;

    // Inertia scrolls to the top of the page, or to where it was left in the history.
    document.querySelector('main')?.focus({ preventScroll: true });
  });
}
