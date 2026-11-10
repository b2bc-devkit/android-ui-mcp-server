import { expect, test } from '@playwright/test';
import { closeUi, connectUi, ensureEnglish, showDockSection } from './helpers.js';

test('dashboard renders over CDP with native IPC channel and relocated ADB widget', async () => {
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

  // Header: ADB server controls are gone, MCP controls remain.
  const header = page.locator('.top-meta-card');
  await expect(header.locator('.adb-server-btn')).toHaveCount(0);
  await expect(header.getByText('Stop ADB Server')).toHaveCount(0);
  await expect(header.getByText('Restart ADB Server')).toHaveCount(0);
  await expect(header.locator('.mcp-shutdown-btn')).toContainText('Stop MCP Server');
  await expect(header.locator('.mcp-close-to-tray-btn')).toContainText('Close to Tray');
  await expect(header.locator('.adb-version-widget')).toHaveCount(0);

  // ADB widget lives in the Active sessions card head — activate its
  // top-left tab first (the wizard is the default tab without devices).
  await showDockSection(page, 'sessions');
  const sessionsCard = page
    .locator('.section-card')
    .filter({ has: page.locator('.ant-card-head-title', { hasText: 'Connected Devices' }) });
  await expect(sessionsCard).toHaveCount(1);
  const widget = sessionsCard.locator('.ant-card-extra .adb-version-widget');
  await expect(widget).toHaveCount(1);
  expect(await page.locator('.adb-version-widget').count()).toBe(1);

  // Hover opens the details popover.
  await widget.hover();
  const popover = page.locator('.ant-popover:visible');
  await expect(popover.locator('.ant-popover-title')).toHaveText('ADB process details');
  const bodyText = await popover.locator('.ant-popover-content').innerText();
  expect(bodyText.includes('ADB') || bodyText.includes('ADB missing in system')).toBe(true);
  await page.mouse.move(0, 0);
  await popover.waitFor({ state: 'hidden', timeout: 5_000 }).catch(() => {});

  // UiAutomator server widget sits next to the ADB widget (the Scrcpy
  // widget shares the `uia-status-widget` style — scope by its label).
  const uiaWidget = sessionsCard.locator('.ant-card-extra .uia-status-widget', {
    hasText: 'UiAutomator',
  });
  await expect(uiaWidget).toHaveCount(1);
  await expect(uiaWidget).toContainText('UiAutomator');
  await uiaWidget.hover();
  const uiaPopover = page.locator('.ant-popover:visible', { hasText: 'UiAutomator server' });
  await expect(uiaPopover.locator('.ant-popover-title')).toHaveText('UiAutomator server');
  await page.mouse.move(0, 0);
  await uiaPopover.waitFor({ state: 'hidden', timeout: 5_000 }).catch(() => {});

  // Diagnostics channel badge connects over the native UI event channel.
  const badge = page.locator('.ant-badge', { hasText: 'IPC channel:' });
  await expect(badge).toHaveCount(1);
  const stateTexts = ['connected', 'connecting', 'inactive', 'inactive (USB)', 'error'];
  const badgeText = await badge.innerText();
  expect(stateTexts.some((state) => badgeText.includes(state))).toBe(true);
  await expect(badge).toContainText('connected', { timeout: 10_000 });

  await page.screenshot({ path: 'e2e/artifacts/dashboard.png' });

  expect(consoleErrors, `console errors: ${consoleErrors.join('\n')}`).toHaveLength(0);
  await closeUi(browser);
});
