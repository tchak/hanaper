/** The languages of the interface. The server has the same ones: see `Locale` in src/models/locale.rs. */
export const locales = ['en-GB', 'fr'] as const;

export type Locale = (typeof locales)[number];

export const sourceLocale: Locale = 'en-GB';

/** What each language calls itself, for whoever reads no other. */
export const localeNames: Record<Locale, string> = { 'en-GB': 'English', fr: 'Français' };
