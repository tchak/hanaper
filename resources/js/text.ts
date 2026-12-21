/** A text as the server keeps it, without the spaces around it. */
export function trimmed(text: string): string {
  // Not `trim()`, which goes by a list of spaces of its own.
  return text.replace(/^\p{White_Space}+/u, '').replace(/\p{White_Space}+$/u, '');
}

/** A text as it is searched: neither its capitals nor its accents matter, as they don't to the server. */
export function folded(text: string, locale: string): string {
  return text
    .normalize('NFD')
    .replace(/\p{Diacritic}/gu, '')
    .toLocaleLowerCase(locale);
}
