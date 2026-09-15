import { fileURLToPath } from 'node:url';
import { defineConfig } from '@playwright/test';

const globalSetup = fileURLToPath(new URL('./e2e/global-setup.ts', import.meta.url));
const globalTeardown = fileURLToPath(new URL('./e2e/global-teardown.ts', import.meta.url));

export default defineConfig({
  testDir: './e2e',
  globalSetup,
  globalTeardown,
  // Spec files run in alphabetical order on a single worker: `ui-*.spec.ts`
  // before `zz-shutdown.spec.ts`, which terminates the app.
  fullyParallel: false,
  workers: 1,
  retries: 0,
  reporter: [['list'], ['html', { open: 'never' }]],
  use: {
    trace: 'on-first-retry',
    headless: true,
  },
  projects: [
    {
      name: 'node',
      use: { browserName: 'chromium' },
    },
  ],
});
