/** A text as the server keeps it, without the spaces around it. */
export function trimmed(text: string): string {
  // Not `trim()`, which goes by a list of spaces of its own.
  return text.replace(/^\p{White_Space}+/u, '').replace(/\p{White_Space}+$/u, '');
}

/** What the server spells out in plain letters, or as a plain apostrophe, that taking the accents off doesn't give. */
const spelled: Record<string, string> = { œ: 'oe', æ: 'ae', ß: 'ss', '’': "'", '‘': "'" };

/**
 * A text as it is searched: neither its capitals nor its accents matter, nor how its ligatures and its apostrophes
 * are typed. The server goes further, as it writes every letter in ASCII: this only follows it for what a text in
 * French or in English has, and a letter such as `ø` or `ł` is still found only as it is written.
 */
export function folded(text: string, locale: string): string {
  return text
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .toLocaleLowerCase(locale)
    .replace(/[œæß’‘]/g, (letter) => spelled[letter]);
}
