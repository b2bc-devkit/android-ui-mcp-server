import { expect, test, type Page } from '@playwright/test';
import { closeUi, connectUi } from './helpers.js';

/// Force English so text-based locators are stable across host locales.
async function ensureEnglish(page: Page): Promise<void> {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'languages', { get: () => ['en-US', 'en'] });
    Object.defineProperty(navigator, 'language', { get: () => 'en-US' });
  });
  await page.reload();
  await page.waitForSelector('.section-card', { timeout: 15_000 });
}

/// Read a computed CSS property of the first element matching `selector`.
async function computedStyle(
  page: Page,
  selector: string,
  prop: string,
): Promise<string | null> {
  return page.evaluate(
    ([sel, property]) => {
      const el = document.querySelector(sel);
      if (!el) return null;
      return getComputedStyle(el).getPropertyValue(property as string);
    },
    [selector, prop] as const,
  );
}

test('IntelliJ New UI layout: no global scroll, docked panes, design tokens', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  await ensureEnglish(page);

  // ── No window overflow ────────────────────────────────────────────────
  const overflow = await page.evaluate(() => ({
    vertical: document.documentElement.scrollHeight > window.innerHeight,
    horizontal: document.documentElement.scrollWidth > window.innerWidth,
    bodyOverflow: getComputedStyle(document.documentElement).overflow,
  }));
  expect(overflow.vertical, 'document must not scroll vertically').toBe(false);
  expect(overflow.horizontal, 'document must not scroll horizontally').toBe(false);
  expect(overflow.bodyOverflow).toBe('hidden');

  // ── Structural chrome ─────────────────────────────────────────────────
  await expect(page.locator('.topbar')).toHaveCount(1);
  const topbarBox = await page.locator('.topbar').boundingBox();
  expect(topbarBox?.height).toBe(36);
  expect(await computedStyle(page, '.topbar', 'border-bottom-color')).toBe('rgb(57, 59, 64)');

  // Docked panes: left tool column + right split column, separated by a
  // 1px divider (react-resizable-panels separator).
  await expect(page.locator('.pane-left')).toHaveCount(1);
  await expect(page.locator('.pane-right')).toHaveCount(1);
  await expect(page.locator('.pane-separator')).toHaveCount(2);

  // ── Design tokens (computed styles) ───────────────────────────────────
  expect(await computedStyle(page, '.app-root', 'background-color')).toBe('rgb(30, 31, 34)');
  expect(await computedStyle(page, '.pane-left', 'background-color')).toBe('rgb(43, 45, 48)');
  expect(await computedStyle(page, '.tool-window-header', 'background-color')).toBe(
    'rgb(38, 40, 43)',
  );
  expect(await computedStyle(page, '.tool-window-header', 'height')).toBe('28px');

  // Buttons: compact height, 4px radius — never pill-shaped.
  const shutdownBtn = page.locator('.mcp-shutdown-btn');
  await expect(shutdownBtn).toBeVisible();
  expect(await computedStyle(page, '.mcp-shutdown-btn', 'border-radius')).toBe('4px');
  const btnBox = await shutdownBtn.boundingBox();
  expect(btnBox?.height).toBeLessThanOrEqual(26);

  // ── Tool-window headers collapse/expand ───────────────────────────────
  const sessionsCard = page
    .locator('.section-card')
    .filter({ has: page.locator('.ant-card-head-title', { hasText: 'Connected Devices' }) });
  const toggle = sessionsCard.locator('.section-collapse-btn');
  await toggle.click();
  await expect(sessionsCard).toHaveClass(/is-collapsed/);
  await toggle.click();
  await expect(sessionsCard).not.toHaveClass(/is-collapsed/);

  // ── Live Preview tool window: tab bar + vertical control strip ────────
  const preview = page.locator('.live-preview-section');
  await expect(preview.locator('.live-preview-tabbar')).toHaveCount(1);
  await expect(preview.locator('.live-preview-controls')).toHaveCount(1);
  await expect(preview.locator('.live-preview-stage')).toHaveCount(1);
  // Hardware buttons exist but are disabled while nothing is streaming.
  const ctrlButtons = preview.locator('.live-preview-ctrl-btn');
  expect(await ctrlButtons.count()).toBeGreaterThanOrEqual(8);
  await expect(ctrlButtons.first()).toBeDisabled();

  // ── Diagnostics pane renders the console region ───────────────────────
  const diagnostics = page.locator('.diagnostics-section');
  await expect(diagnostics.locator('.diagnostics-statusbar')).toHaveCount(1);
  await expect(diagnostics.locator('.diagnostics-console-wrap')).toHaveCount(1);
  await expect(diagnostics.locator('.ant-badge', { hasText: 'IPC channel:' })).toHaveCount(1);

  // ── Functional integrity: icon buttons dispatch real IPC invocations ──
  // `__E2E_INVOCATIONS__` is recorded by the browser-side Tauri shim (and
  // mirrors what a real WebView would send). Read-only commands are used so
  // no emulator/device side effects occur.
  const invocations = () =>
    page.evaluate(
      () =>
        (window as unknown as { __E2E_INVOCATIONS__: { cmd: string; args: unknown }[] })
          .__E2E_INVOCATIONS__ ?? [],
    );

  // Emulator "Refresh" icon button → ui_command(emulators.refresh).
  const emulatorsCard = page
    .locator('.section-card')
    .filter({ has: page.locator('.ant-card-head-title', { hasText: 'Emulators' }) });
  await emulatorsCard.locator('.icon-btn[title="Refresh"]').click();
  await expect
    .poll(async () =>
      (await invocations()).some(
        (i) =>
          i.cmd === 'ui_command' &&
          JSON.stringify(i.args).includes('emulators.refresh'),
      ),
    )
    .toBe(true);

  // Diagnostics "Clear Log" → ui_command(control.log.clear).
  await diagnostics.getByText('Clear Log').click();
  await expect
    .poll(async () =>
      (await invocations()).some(
        (i) => i.cmd === 'ui_command' && JSON.stringify(i.args).includes('control.log.clear'),
      ),
    )
    .toBe(true);

  // ── Left pane collapse via topbar toggle ──────────────────────────────
  await page.locator('[data-testid="toggle-left-pane"]').click();
  await expect
    .poll(async () => {
      const box = await page.locator('.pane-left').boundingBox();
      return box?.width ?? -1;
    })
    .toBe(0);
  await page.locator('[data-testid="toggle-left-pane"]').click();
  await expect
    .poll(async () => {
      const box = await page.locator('.pane-left').boundingBox();
      return box?.width ?? -1;
    })
    .toBeGreaterThan(200);

  await page.screenshot({ path: 'e2e/artifacts/android-studio-ui-check.png', fullPage: false });
  await closeUi(browser);
});
