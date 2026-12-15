import { expect, test } from '@playwright/test';
import { closeUi, connectUi, ensureEnglish } from './helpers.js';

test('dashboard renders over CDP with the unified shell and bottom status bar', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();

  const consoleErrors: string[] = [];
  page.on('console', (msg) => {
    if (msg.type() === 'error') consoleErrors.push(msg.text());
  });
  page.on('pageerror', (error) => consoleErrors.push(String(error)));

  await ensureEnglish(page);

  await expect(page).toHaveTitle('Android UI MCP Server');
  expect(await page.evaluate(() => Boolean((window as any).__TAURI_INTERNALS__))).toBe(true);
  expect(await page.locator('.section-card').count()).toBeGreaterThanOrEqual(8);

  // Header: ADB server controls and the old big Stop button are gone — the
  // MCP server state is a compact status pill.
  const header = page.locator('.top-meta-card');
  await expect(header.locator('.adb-server-btn')).toHaveCount(0);
  await expect(header.getByText('Stop ADB Server')).toHaveCount(0);
  await expect(header.getByText('Restart ADB Server')).toHaveCount(0);
  await expect(header.locator('.mcp-shutdown-btn')).toHaveCount(0);
  const mcpPill = header.locator('[data-testid="mcp-status-pill"]');
  await expect(mcpPill).toHaveCount(1);
  await expect(mcpPill).toContainText(/MCP/);

  // The command palette trigger fills the center of the bar.
  await expect(header.locator('[data-testid="command-palette-trigger"]')).toHaveCount(1);

  // The bottom status bar carries the global telemetry: ADB widget on the
  // left, IPC state / uptime / version on the right.
  const statusbar = page.locator('[data-testid="statusbar"]');
  await expect(statusbar).toHaveCount(1);
  const widget = statusbar.locator('.adb-version-widget');
  await expect(widget).toHaveCount(1);
  // Exactly one ADB widget in the whole page (no duplicates in panel headers).
  expect(await page.locator('.adb-version-widget').count()).toBe(1);

  // Hover opens the details popover.
  await widget.hover();
  const popover = page.locator('.ant-popover:visible');
  await expect(popover.locator('.ant-popover-title')).toHaveText('ADB process details');
  const bodyText = await popover.locator('.ant-popover-content').innerText();
  expect(bodyText.includes('ADB') || bodyText.includes('ADB missing in system')).toBe(true);
  await page.mouse.move(0, 0);
  await popover.waitFor({ state: 'hidden', timeout: 5_000 }).catch(() => {});

  // UiAutomator server widget sits next to the ADB widget in the status bar.
  const uiaWidget = statusbar.locator('.uia-status-widget', {
    hasText: 'UiAutomator',
  });
  await expect(uiaWidget).toHaveCount(1);
  await expect(uiaWidget).toContainText('UiAutomator');
  await uiaWidget.hover();
  const uiaPopover = page.locator('.ant-popover:visible', { hasText: 'UiAutomator server' });
  await expect(uiaPopover.locator('.ant-popover-title')).toHaveText('UiAutomator server');
  await page.mouse.move(0, 0);
  await uiaPopover.waitFor({ state: 'hidden', timeout: 5_000 }).catch(() => {});

  // The IPC channel state connects over the native UI event channel and is
  // reported in the status bar.
  const ipc = statusbar.locator('[data-testid="statusbar-ipc"]');
  await expect(ipc).toHaveCount(1);
  const stateTexts = ['connected', 'connecting', 'inactive', 'inactive (USB)', 'error'];
  const ipcText = await ipc.innerText();
  expect(stateTexts.some((state) => ipcText.includes(state))).toBe(true);
  await expect(ipc).toContainText('connected', { timeout: 10_000 });

  // Uptime renders in the humanized format (not raw seconds).
  const uptime = statusbar.locator('[data-testid="statusbar-uptime"]');
  await expect(uptime).toHaveCount(1);
  await expect(uptime).not.toContainText(/^\D*\d{4,}s/);

  await page.screenshot({ path: 'e2e/artifacts/dashboard.png' });

  expect(consoleErrors, `console errors: ${consoleErrors.join('\n')}`).toHaveLength(0);
  await closeUi(browser);
});
