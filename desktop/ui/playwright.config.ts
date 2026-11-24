import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  outputDir: './shots/.pw',
  reporter: 'list',
  use: { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 },
  webServer: {
    command: 'npm run build && npm run preview -- --port 4173 --strictPort',
    url: 'http://localhost:4173',
    reuseExistingServer: true,
    timeout: 300_000,
  },
});
