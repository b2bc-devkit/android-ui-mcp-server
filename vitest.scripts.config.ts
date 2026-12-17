import { defineConfig } from 'vitest/config';

/// Vitest config for build scripts (`scripts/*.test.mjs`).
/// Separate from `ui/vite.config.ts` which targets the React frontend tests.
export default defineConfig({
  test: {
    environment: 'node',
    // CI runs the gate with several cargo compiles in parallel; on a loaded
    // runner even trivial tests can take seconds to be scheduled, so the
    // default 5s timeout produced starvation flakes there (never locally).
    include: ['scripts/**/*.test.mjs'],
    testTimeout: 30000,
  },
});
