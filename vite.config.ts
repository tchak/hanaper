import inertia from '@inertiajs/vite';
import optimizeLocales from '@react-aria/optimize-locales-plugin';
import { lingui } from '@lingui/vite-plugin';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins } from 'vite-plus';
import { playwright } from 'vite-plus/test/browser-playwright';

import { locales } from './resources/js/i18n/locales';

export default defineConfig({
  lint: {
    ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**'],
    options: { denyWarnings: true, typeAware: true, typeCheck: true },
  },
  fmt: {
    printWidth: 120,
    tabWidth: 2,
    singleQuote: true,
    // `laravel lang:publish` has its own way of writing lang/.
    ignorePatterns: ['**/*.md', 'resources/views/**', 'lang/**'],
  },
  test: {
    projects: [
      { extends: true, test: { name: 'logic', include: ['resources/js/**/*.test.ts'] } },
      {
        extends: true,
        test: {
          name: 'components',
          include: ['resources/js/**/*.test.tsx'],
          setupFiles: ['resources/js/testing/setup.ts'],
          // React Aria goes by the focus, the pointer and the layout, which only a browser has.
          browser: {
            enabled: true,
            headless: true,
            provider: playwright(),
            instances: [{ browser: 'chromium', viewport: { width: 1280, height: 900 } }],
            screenshotFailures: false,
          },
        },
      },
    ],
  },
  plugins: lazyPlugins(() => [
    // It is about serving and building the assets, which the tests do without, and refuses to serve them in CI.
    !process.env.VITEST &&
      laravel({
        input: 'resources/js/app.tsx',
        refresh: ['resources/views/**'],
        // The Rust server uses HTTP by default.
        detectTls: false,
      }),
    inertia(),
    // React Aria comes with what it says in some thirty languages. It falls back on its own, American English.
    optimizeLocales.vite({ locales: ['en-US', ...locales] }),
    lingui({ macroTransform: true }),
    // Comes after Lingui, whose macros can't be told any longer once the compiler has been through a component.
    react({ compiler: true }),
    tailwindcss(),
  ]),
  server: {
    host: 'localhost',
    // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
    watch: { ignored: ['**/storage/**', '**/target/**'] },
  },
});
