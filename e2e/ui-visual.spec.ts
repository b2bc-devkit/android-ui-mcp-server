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
  // Borderless titlebar — separation is tonal, not a structural divider.
  expect(await computedStyle(page, '.topbar', 'border-bottom-width')).toBe('0px');

  // Docked panes: left tool column + center + right split column, separated
  // by 6px transparent canvas gutters — two column separators plus the inner
  // top/bottom split inside each side column (react-resizable-panels separators).
  await expect(page.locator('.pane-left')).toHaveCount(1);
  await expect(page.locator('.pane-right')).toHaveCount(1);
  await expect(page.locator('.pane-separator')).toHaveCount(4);

  // ── Design tokens (computed styles) — borderless tonal-island palette ──
  expect(await computedStyle(page, '.app-root', 'background-color')).toBe('rgb(11, 13, 17)');
  expect(await computedStyle(page, '.pane-left', 'background-color')).toBe('rgba(0, 0, 0, 0)');
  expect(await computedStyle(page, '.dock-panel', 'background-color')).toBe('rgb(19, 22, 28)');
  expect(await computedStyle(page, '.dock-panel', 'border-top-left-radius')).toBe('10px');
  expect(await computedStyle(page, '.tool-window-header', 'background-color')).toBe(
    'rgba(0, 0, 0, 0)',
  );
  // Headers keep a 36px minimum with compact 5px vertical padding.
  expect(await computedStyle(page, '.tool-window-header', 'padding-top')).toBe('5px');
  expect(await computedStyle(page, '.tool-window-header', 'padding-bottom')).toBe('5px');

  // The primary canvas gutters are present but invisible at rest.
  const separatorWidths = await page
    .locator('.pane-separator[aria-orientation="vertical"]')
    .evaluateAll((els) => els.map((el) => Math.round(el.getBoundingClientRect().width)));
  expect(separatorWidths.length).toBeGreaterThan(0);
  expect(Math.min(...separatorWidths)).toBe(6);

  // Rail buttons use the same 6px canvas gutter as neighbouring islands:
  // exactly one gutter between a square button and its adjacent tool panel.
  const railSpacing = await page.evaluate(() => {
    const leftButton = document.querySelector('.dock-strip-left .dock-strip-btn');
    const leftPane = document.querySelector('.pane-left');
    const rightButton = document.querySelector('.dock-strip-right .dock-strip-btn');
    const rightPane = document.querySelector('.dock-panel-right');
    if (!leftButton || !leftPane || !rightButton || !rightPane) return null;
    const lb = leftButton.getBoundingClientRect();
    const lp = leftPane.getBoundingClientRect();
    const rb = rightButton.getBoundingClientRect();
    const rp = rightPane.getBoundingClientRect();
    return {
      left: lp.left - (lb.left + lb.width),
      right: rb.left - (rp.left + rp.width),
    };
  });
  expect(railSpacing).not.toBeNull();
  expect(Math.round(railSpacing?.left ?? -1)).toBe(6);
  expect(Math.round(railSpacing?.right ?? -1)).toBe(6);

  // The bottom status bar is canvas-native — no top hairline.
  expect(await computedStyle(page, '.statusbar', 'border-top-width')).toBe('0px');

  // Strict border policy across the primary chrome: tonal separation only.
  // Hover a rail button deliberately — even Ant Design's hover state must
  // stay borderless instead of only passing when the pointer is elsewhere.
  await page.locator('.dock-strip-btn').first().hover();
  const structuralBorderAudit = await page.evaluate(() => {
    const selectors = [
      '.topbar',
      '.statusbar',
      '.dock-panel',
      '.section-card',
      '.tool-window-header',
      '.command-palette-trigger',
      '.diagnostics-filter-input',
      '.log-filter-menu .app-btn',
      '.live-preview-tabbar',
      '.live-preview-tab',
      '.dock-strip-btn',
    ];
    return selectors.flatMap((selector) =>
      [...document.querySelectorAll(selector)].map((el) => ({
        selector,
        width: getComputedStyle(el).borderTopWidth,
      })),
    );
  });
  expect(structuralBorderAudit.length).toBeGreaterThan(0);
  for (const item of structuralBorderAudit) {
    expect(item.width, `${item.selector} must be borderless`).toBe('0px');
  }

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
  // A collapsed tool window shrinks its whole resizable panel to the 36px
  // rounded header strip instead of leaving a large empty canvas hole.
  await expect
    .poll(async () => {
      const box = await sessionsCard
        .locator('xpath=ancestor::div[contains(@class,"dock-panel")][1]')
        .boundingBox();
      return box?.height ?? -1;
    })
    .toBeLessThanOrEqual(38);
  await toggle.click();
  await expect(sessionsCard).not.toHaveClass(/is-collapsed/);
  await expect
    .poll(async () => {
      const box = await sessionsCard
        .locator('xpath=ancestor::div[contains(@class,"dock-panel")][1]')
        .boundingBox();
      return box?.height ?? -1;
    })
    .toBeGreaterThan(100);

  // ── Live Preview tool window: pill tabs + focused tonal device stage ───
  const preview = page.locator('.live-preview-section');
  await expect(preview.locator('.live-preview-tabbar')).toHaveCount(1);
  await expect(preview.locator('.live-preview-stage')).toHaveCount(1);
  // The stage carries the subtle central focus glow (radial-gradient background).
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

  // Levels/Components use the shared floating-glass treatment and custom
  // check rows rather than native heavy blue checkbox chrome.
  await diagnostics.getByRole('button', { name: /Levels \(5\/5\)/ }).click();
  const levelsMenu = page.locator('.ant-dropdown-menu:visible').first();
  await expect(levelsMenu).toBeVisible();
  expect(await computedStyle(page, '.ant-dropdown-menu', 'border-top-width')).toBe('0px');
  expect(await computedStyle(page, '.ant-dropdown-menu', 'border-top-left-radius')).toBe('10px');
  expect(await computedStyle(page, '.ant-dropdown-menu', 'backdrop-filter')).toBe('blur(16px)');
  await expect(levelsMenu.locator('.log-filter-option')).toHaveCount(5);
  await expect(levelsMenu.locator('input[type="checkbox"].log-filter-native')).toHaveCount(5);
  await expect(levelsMenu.locator('.log-level-icon-info')).toHaveCount(1);
  await page.screenshot({ path: 'e2e/artifacts/devin-ui-levels-menu.png', fullPage: false });
  await page.keyboard.press('Escape');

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

  // ── Left island visibility via strip icon ────────────────────────────
  // Sessions is the active top-left island here (activated above), so
  // clicking its strip icon hides only that island; the bottom-left island
  // and the column itself remain visible. Clicking again restores it.
  await page.locator('[data-testid="dock-strip-sessions"]').click();
  await expect(page.locator('.dock-panel-leftTop')).toHaveCount(0);
  await expect(page.locator('.dock-panel-leftBottom')).toHaveCount(1);
  await expect(page.locator('.pane-left')).toHaveCount(1);
  await expect(page.locator('.dock-strip-left')).toHaveCount(1);
  await page.locator('[data-testid="dock-strip-sessions"]').click();
  await expect(page.locator('.dock-panel-leftTop')).toHaveCount(1);
  await expect
    .poll(async () => {
      const box = await page.locator('.pane-left').boundingBox();
      return box?.width ?? -1;
    })
    .toBeGreaterThan(200);

  // ── Right island visibility via strip icon ───────────────────────────
  await page.locator('[data-testid="dock-strip-emulators"]').click();
  await expect(page.locator('.dock-panel-rightBottom')).toHaveCount(0);
  await expect(page.locator('.dock-panel-rightTop')).toHaveCount(1);
  await expect(page.locator('.dock-panel-right')).toHaveCount(1);
  await expect(page.locator('.dock-strip-right')).toHaveCount(1);
  await page.locator('[data-testid="dock-strip-emulators"]').click();
  await expect(page.locator('.dock-panel-rightBottom')).toHaveCount(1);
  await expect
    .poll(async () => {
      const box = await page.locator('.dock-panel-right').boundingBox();
      return box?.width ?? -1;
    })
    .toBeGreaterThan(200);

  // Every rendered icon is the shared stroke-based SVG family at 1.5px and
  // uses the strict 12/14/16/18px size ramp.
  const iconAudit = await page.locator('svg.codicon:visible').evaluateAll((icons) =>
    icons.map((el) => ({
      strokeWidth: Number.parseFloat(getComputedStyle(el).strokeWidth),
      fontSize: Number.parseFloat(getComputedStyle(el).fontSize),
      tag: el.tagName.toLowerCase(),
      className: el.getAttribute('class') ?? '',
    })),
  );
  expect(iconAudit.length).toBeGreaterThan(10);
  for (const icon of iconAudit) {
    expect(icon.tag, icon.className).toBe('svg');
    expect(icon.strokeWidth, icon.className).toBe(1.5);
    expect([12, 14, 16, 18], icon.className).toContain(icon.fontSize);
  }

  await page.screenshot({ path: 'e2e/artifacts/devin-ui-check.png', fullPage: false });
  await closeUi(browser);
});
