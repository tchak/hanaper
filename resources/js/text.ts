/** A text as it is searched: neither its capitals nor its accents matter, as they don't to the server. */
export function folded(text: string, locale: string): string {
  return text
    .normalize('NFD')
    .replace(/\p{Diacritic}/gu, '')
    .toLocaleLowerCase(locale);
}
