import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';
import { I18nProvider } from '@lingui/react';
import { I18nProvider as AriaI18nProvider } from 'react-aria-components';

import { i18n } from './i18n';
import { focusPages } from './pageFocus';

void createInertiaApp({
  serverHead: true,
  // As the server writes those of its own pages, such as errors.
  title: (title, { props }) => (title === props.name ? title : `${title} · ${String(props.name)}`),
  progress: {
    color: 'var(--color-primary)',
  },
  withApp: (app) => (
    <I18nProvider i18n={i18n}>
      {/* React Aria goes by the language of the browser otherwise, in its fields and in what it says. */}
      <AriaI18nProvider locale={i18n.locale}>{app}</AriaI18nProvider>
    </I18nProvider>
  ),
});

if (typeof document !== 'undefined') focusPages();

if (import.meta.env.DEV && typeof document !== 'undefined') {
  document.addEventListener('laravel:restarted', (event) => {
    event.preventDefault();
    router.reload();
  });
}
