import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { fileURLToPath } from 'node:url';
import { readFileSync } from 'node:fs';
import { lucideDeepImports } from './vite-plugin-lucide-deep';

const pkg = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8'));

// Single source for board data: the repo's boards/ folder (also embedded by src-tauri).
const boards = fileURLToPath(new URL('../../boards', import.meta.url));

const components = fileURLToPath(new URL('../../components', import.meta.url));

// Repo root: legal texts (NOTICE, THIRD_PARTY_LICENSES.md) are bundled into the app for the About dialog.
const legal = fileURLToPath(new URL('../..', import.meta.url));

export default defineConfig({
  plugins: [lucideDeepImports(), svelte()],
  clearScreen: false,
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  resolve: { alias: { '@boards': boards, '@components': components, '@legal': legal, '@monaco': fileURLToPath(new URL('./node_modules/monaco-editor', import.meta.url)) } },
  server: { port: 1420, strictPort: true, fs: { allow: ['../..'] } },
  test: { include: ['src/**/*.test.ts'] },
});
