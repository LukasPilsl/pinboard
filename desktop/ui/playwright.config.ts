import { defineConfig } from '@playwright/test';

// PB_PORT picks a private preview port when another run already holds 4173.
const PORT = process.env.PB_PORT ?? '4173';

export default defineConfig({
  testDir: './tests',
  outputDir: './shots/.pw',
  reporter: 'list',
  use: { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 },
  webServer: {
    command: `npm run build && npm run preview -- --port ${PORT} --strictPort`,
    url: `http://localhost:${PORT}`,
    reuseExistingServer: true,
    timeout: 300_000,
  },
});
