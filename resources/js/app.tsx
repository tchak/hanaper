import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';
import { I18nProvider } from '@lingui/react';
import { I18nProvider as AriaI18nProvider } from 'react-aria-components';

import { i18nOf, loadLocale, loadLocales } from './i18n';
import { focusPages } from './pageFocus';
import type { SharedProps } from './types';

// A page is all in one language, which another only takes the place of along with the page. The server renders any.
await (typeof document === 'undefined' ? loadLocales() : loadLocale(document.documentElement.lang));

void createInertiaApp<SharedProps>({
  serverHead: true,
  progress: {
    color: 'var(--color-primary)',
  },
  withApp: (app, { page }) => {
    const i18n = i18nOf(page.props.locale);

    return (
      <I18nProvider i18n={i18n}>
        {/* React Aria goes by the language of the browser otherwise, in its fields and in what it says. */}
        <AriaI18nProvider locale={i18n.locale}>{app}</AriaI18nProvider>
      </I18nProvider>
    );
  },
});

if (typeof document !== 'undefined') focusPages();

if (import.meta.env.DEV && typeof document !== 'undefined') {
  document.addEventListener('laravel:restarted', (event) => {
    event.preventDefault();
    router.reload();
  });
}
