import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { fileURLToPath } from 'node:url';
import { lucideDeepImports } from './vite-plugin-lucide-deep';

// Single source for board data: the repo's boards/ folder (also embedded by src-tauri).
const boards = fileURLToPath(new URL('../../boards', import.meta.url));

const components = fileURLToPath(new URL('../../components', import.meta.url));

export default defineConfig({
  plugins: [lucideDeepImports(), svelte()],
  clearScreen: false,
  resolve: { alias: { '@boards': boards, '@components': components } },
  server: { port: 1420, strictPort: true, fs: { allow: ['../..'] } },
  test: { include: ['src/**/*.test.ts'] },
});
