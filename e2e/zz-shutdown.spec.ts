import fs from 'node:fs';
import { expect, test } from '@playwright/test';
import { connectUi, discoveryFilePath, pidFile } from './helpers.js';

// Runs last alphabetically: exits the app via request_app_shutdown and
// verifies the deterministic MCP listener shutdown (no sleep-based wait).
test('request_app_shutdown removes discovery file and exits the process', async () => {
  test.setTimeout(60_000);
  const { page } = await connectUi();

  const pid = Number(fs.readFileSync(pidFile, 'utf8').trim());
  const discoveryFile = discoveryFilePath();
  expect(fs.existsSync(discoveryFile)).toBe(true);

  // The invoke may resolve or the webview may tear down mid-call; either way
  // the shutdown path ran.
  await page
    .evaluate(async () => {
      await (window as any).__TAURI_INTERNALS__.invoke('request_app_shutdown');
    })
    .catch(() => {});

  const pidAlive = (p: number): boolean => {
    try {
      process.kill(p, 0);
      return true;
    } catch {
      return false;
    }
  };

  await expect
    .poll(() => fs.existsSync(discoveryFile), { timeout: 5_000 })
    .toBe(false);
  await expect
    .poll(() => pidAlive(pid), { timeout: 10_000 })
    .toBe(false);
});
