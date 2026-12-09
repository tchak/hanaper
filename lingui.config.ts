import { defineConfig } from '@lingui/cli';
import { formatter } from '@lingui/format-po';

import { locales, sourceLocale } from './resources/js/i18n/locales';

export default defineConfig({
  sourceLocale,
  locales: [...locales],
  catalogs: [
    {
      path: '<rootDir>/resources/js/locales/{locale}/messages',
      include: ['resources/js'],
    },
  ],
  format: formatter({ lineNumbers: false }),
  macro: {
    jsxPlaceholderDefaults: { a: 'link', br: 'lineBreak', strong: 'bold', em: 'emphasis' },
  },
});
