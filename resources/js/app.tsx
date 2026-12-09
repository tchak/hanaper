import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';
import { I18nProvider } from '@lingui/react';

import { i18n } from './i18n';

void createInertiaApp({
  serverHead: true,
  progress: {
    color: '#F53003',
  },
  withApp: (app) => <I18nProvider i18n={i18n}>{app}</I18nProvider>,
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
  document.addEventListener('laravel:restarted', (event) => {
    event.preventDefault();
    router.reload();
  });
}
