import { expect, test, type Page } from '@playwright/test';
import {
  closeUi,
  connectUi,
  ensureEnglish,
  ipcJournalAvailable,
  resetDockLayout,
  showDockSection,
} from './helpers.js';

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

test('Devin IDE-style layout: no global scroll, docked panes, design tokens', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  await page.waitForSelector('.section-card:visible', { timeout: 15_000 });
  await resetDockLayout(page);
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
  expect(topbarBox?.height).toBeGreaterThanOrEqual(36);
  // Connection status no longer rendered in the topbar.
  await expect(page.locator('.topbar-status')).toHaveCount(0);
  // Hairline divider — barely visible, holds the geometry.
  expect(await computedStyle(page, '.topbar', 'border-bottom-color')).toBe(
    'rgba(255, 255, 255, 0.06)',
  );

  // Docked panes: left tool column + center + right split column, separated
  // by 1px dividers — two column separators plus the inner top/bottom split
  // inside each side column (react-resizable-panels separators).
  await expect(page.locator('.pane-left')).toHaveCount(1);
  await expect(page.locator('.pane-right')).toHaveCount(1);
  await expect(page.locator('.pane-separator')).toHaveCount(4);

  // ── Design tokens (computed styles) — layered dark palette ───────────
  expect(await computedStyle(page, '.app-root', 'background-color')).toBe('rgb(9, 10, 12)');
  expect(await computedStyle(page, '.pane-left', 'background-color')).toBe('rgb(17, 18, 22)');
  expect(await computedStyle(page, '.tool-window-header', 'background-color')).toBe(
    'rgb(17, 18, 22)',
  );
  // Headers keep a 28px minimum but add 5px vertical padding.
  expect(await computedStyle(page, '.tool-window-header', 'padding-top')).toBe('5px');
  expect(await computedStyle(page, '.tool-window-header', 'padding-bottom')).toBe('5px');

  // The MCP server state is a compact borderless status pill in the header —
  // the old big framed shutdown button is gone.
  const mcpPill = page.locator('[data-testid="mcp-status-pill"]');
  await expect(mcpPill).toBeVisible();
  const pillBox = await mcpPill.boundingBox();
  expect(pillBox?.height).toBeLessThanOrEqual(26);

  // The bottom status bar carries the global telemetry.
  await expect(page.locator('[data-testid="statusbar"]')).toHaveCount(1);

  // ── Tool-window headers collapse/expand ───────────────────────────────
  // Connected Devices lives in the top-left tabbed panel — activate its tab
  // first (the wizard is the default tab when no device is attached).
  await showDockSection(page, 'sessions');
  const sessionsCard = page
    .locator('.section-card')
    .filter({ has: page.locator('.ant-card-head-title', { hasText: 'Connected Devices' }) });
  const toggle = sessionsCard.locator('.section-collapse-btn');
  await toggle.click();
  await expect(sessionsCard).toHaveClass(/is-collapsed/);
  await toggle.click();
  await expect(sessionsCard).not.toHaveClass(/is-collapsed/);

  // ── Live Preview tool window: tab bar + dot-grid device stage ─────────
  const preview = page.locator('.live-preview-section');
  await expect(preview.locator('.live-preview-tabbar')).toHaveCount(1);
  await expect(preview.locator('.live-preview-stage')).toHaveCount(1);
  // The stage carries the Figma-style dot grid (radial-gradient background).
  const stageBg = await computedStyle(page, '.live-preview-stage', 'background-image');
  expect(stageBg).toContain('radial-gradient');
  // The labeled control strip is gone — the floating dock only appears over
  // a live stream, so without a device there is no dock at all.
  await expect(preview.locator('.live-preview-controls')).toHaveCount(0);
  await expect(preview.locator('.live-preview-dock')).toHaveCount(0);

  // ── Diagnostics pane renders the word-wrapping log stream ─────────────
  const diagnostics = page.locator('.diagnostics-section');
  await expect(diagnostics.locator('.diagnostics-console-wrap')).toHaveCount(1);
  await expect(diagnostics.locator('.log-stream')).toHaveCount(1);
  // The free-text filter input sits in the single filter row.
  await expect(diagnostics.locator('.diagnostics-filter-input input')).toHaveCount(1);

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
  await showDockSection(page, 'emulators');
  const emulatorsCard = page
    .locator('.section-card')
    .filter({ has: page.locator('.ant-card-head-title', { hasText: 'Emulators' }) });
  await emulatorsCard.locator('.icon-btn[title="Refresh"]').click();
  if (ipcJournalAvailable) {
    await expect
      .poll(async () =>
        (await invocations()).some(
          (i) =>
            i.cmd === 'ui_command' &&
            JSON.stringify(i.args).includes('emulators.refresh'),
        ),
      )
      .toBe(true);
  }

  // Diagnostics "Clear Log" → ui_command(control.log.clear).
  await diagnostics.locator('.tool-window-actions button[title="Clear Log"]').click();
  if (ipcJournalAvailable) {
    await expect
      .poll(async () =>
        (await invocations()).some(
          (i) => i.cmd === 'ui_command' && JSON.stringify(i.args).includes('control.log.clear'),
        ),
      )
      .toBe(true);
  }

  // ── Left pane collapse via topbar toggle → IntelliJ edge icon strip ───
  await page.locator('[data-testid="toggle-left-pane"]').click();
  await expect(page.locator('.pane-left')).toHaveCount(0);
  await expect(page.locator('.dock-strip-left')).toHaveCount(1);
  await page.locator('[data-testid="toggle-left-pane"]').click();
  await expect
    .poll(async () => {
      const box = await page.locator('.pane-left').boundingBox();
      return box?.width ?? -1;
    })
    .toBeGreaterThan(200);

  // ── Right pane collapse via topbar toggle ────────────────────────────
  await page.locator('[data-testid="toggle-right-pane"]').click();
  await expect(page.locator('.dock-panel-right')).toHaveCount(0);
  await expect(page.locator('.dock-strip-right')).toHaveCount(1);
  await page.locator('[data-testid="toggle-right-pane"]').click();
  await expect
    .poll(async () => {
      const box = await page.locator('.dock-panel-right').boundingBox();
      return box?.width ?? -1;
    })
    .toBeGreaterThan(200);

  await page.screenshot({ path: 'e2e/artifacts/devin-ui-check.png', fullPage: false });
  await closeUi(browser);
});
