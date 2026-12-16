import inertia from '@inertiajs/vite';
import { lingui } from '@lingui/vite-plugin';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins } from 'vite-plus';

export default defineConfig({
  lint: {
    ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**'],
    options: { denyWarnings: true, typeAware: true, typeCheck: true },
  },
  fmt: {
    printWidth: 120,
    tabWidth: 2,
    singleQuote: true,
    ignorePatterns: ['**/*.md', 'resources/views/**'],
  },
  test: {
    include: ['resources/js/**/*.test.{ts,tsx}'],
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
    react(),
    lingui({ macroTransform: true }),
    tailwindcss(),
  ]),
  server: {
    host: 'localhost',
    // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
    watch: { ignored: ['**/storage/**', '**/target/**'] },
  },
});
