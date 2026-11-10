import { expect, test } from '@playwright/test';
import { closeUi, connectUi, showDockSection } from './helpers.js';

test('language switch and section collapse toggle', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

  const sessionsTitle = page.locator('.ant-card-head-title', { hasText: /Devices|urządzenia/ });
  const enTitle = 'Connected Devices';
  const plTitle = 'Połączone urządzenia';

  const languageSelect = page.locator('.top-control-language .ant-select');
  await expect(languageSelect).toHaveCount(1);

  // Switch to Polish via the Header language Select.
  await languageSelect.click();
  await page.locator('.ant-select-dropdown:visible .ant-select-item', { hasText: 'Polski' }).click();
  await expect(
    page.locator('.ant-card-head-title', { hasText: plTitle }),
  ).toHaveCount(1);
  await expect(page.locator('.ant-badge', { hasText: 'Kanał IPC:' })).toHaveCount(1);

  // Switch back to English.
  await languageSelect.click();
  await page
    .locator('.ant-select-dropdown:visible .ant-select-item', { hasText: 'English' })
    .click();
  await expect(sessionsTitle).toContainText(enTitle);

  // Collapsed state is in-memory only (collapsedSections is React state), so
  // assert the toggle works both ways — no reload persistence check.
  // Activate the Connected Devices tab first (hidden behind the wizard).
  await showDockSection(page, 'sessions');
  const sessionsCard = page
    .locator('.section-card')
    .filter({ has: page.locator('.ant-card-head-title', { hasText: enTitle }) });
  const toggle = sessionsCard.locator('.section-collapse-btn');
  await toggle.click();
  await expect(sessionsCard).toHaveClass(/is-collapsed/);
  await toggle.click();
  await expect(sessionsCard).not.toHaveClass(/is-collapsed/);
  await closeUi(browser);
});
