import { defineConfig } from 'vitest/config';

/// Vitest config for build scripts (`scripts/*.test.mjs`).
/// Separate from `ui/vite.config.ts` which targets the React frontend tests.
export default defineConfig({
  test: {
    environment: 'node',
    include: ['scripts/**/*.test.mjs'],
  },
});
