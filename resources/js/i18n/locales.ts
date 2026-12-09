export const locales = ['en-GB'] as const;

export type Locale = (typeof locales)[number];

export const sourceLocale: Locale = 'en-GB';
