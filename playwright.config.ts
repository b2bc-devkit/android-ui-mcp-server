import { fileURLToPath } from 'node:url';
import { defineConfig } from '@playwright/test';

const globalSetup = fileURLToPath(new URL('./e2e/global-setup.ts', import.meta.url));
const globalTeardown = fileURLToPath(new URL('./e2e/global-teardown.ts', import.meta.url));

export default defineConfig({
  testDir: './e2e',
  globalSetup,
  globalTeardown,
  workers: 1,
  retries: 0,
  reporter: [['list'], ['html', { open: 'never' }]],
  use: {
    baseURL: 'http://127.0.0.1:0',
    trace: 'on-first-retry',
    headless: true,
  },
  projects: [
    {
      name: 'chromium',
      use: { browserName: 'chromium' },
    },
  ],
});
