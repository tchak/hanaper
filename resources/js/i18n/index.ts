import { type I18n, type Messages, setupI18n } from '@lingui/core';

import { type Locale, locales, sourceLocale } from './locales';

// Each is a file of its own, for the browser to load no more than the one it needs.
const catalogs = import.meta.glob<{ messages: Messages }>('../locales/*/messages.po');

/** One for each language that is loaded: the server renders pages in several at once. */
const loaded = new Map<Locale, I18n>();

/** Loads a language, which has to be done before anything is rendered in it. */
export async function loadLocale(code: string): Promise<I18n> {
  const locale = localeOf(code);
  const i18n = loaded.get(locale);
  if (i18n) return i18n;

  const { messages } = await catalogs[`../locales/${locale}/messages.po`]!();
  const created = setupI18n({ locale, messages: { [locale]: messages } });
  loaded.set(locale, created);

  return created;
}

export const loadLocales = () => Promise.all(locales.map(loadLocale));

/** What writes in a language, once it is loaded. */
export function i18nOf(code: string): I18n {
  const i18n = loaded.get(localeOf(code));
  if (!i18n) throw new Error(`The language \`${code}\` isn't loaded.`);

  return i18n;
}

/** The language of a code, or the source one when the interface isn't translated into it. */
function localeOf(code: string): Locale {
  return locales.find((locale) => locale === code) ?? sourceLocale;
}
