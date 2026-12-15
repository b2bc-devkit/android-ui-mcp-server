import { expect, test } from '@playwright/test';
import { closeUi, connectUi, showDockSection } from './helpers.js';

test('language switch and section collapse toggle', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

  const sessionsTitle = page.locator('.ant-card-head-title', { hasText: /Devices|urządzenia/ });
  const enTitle = 'Connected Devices';
  const plTitle = 'Połączone urządzenia';

  // The language select lives in the header Settings popover now.
  await page.locator('[data-testid="settings-control"]').click();
  const popover = page.locator('.ant-popover:visible');
  await expect(popover).toHaveCount(1);
  const languageSelect = popover.locator('.settings-popover-row .ant-select').first();
  await expect(languageSelect).toHaveCount(1);

  // Switch to Polish via the Settings language Select.
  await languageSelect.click();
  await page.locator('.ant-select-dropdown:visible .ant-select-item', { hasText: 'Polski' }).click();
  await expect(
    page.locator('.ant-card-head-title', { hasText: plTitle }),
  ).toHaveCount(1);
  // The command palette trigger follows the active locale.
  await expect(page.locator('[data-testid="command-palette-trigger"]')).toContainText(
    'Szukaj poleceń',
  );

  // Switch back to English.
  await languageSelect.click();
  await page
    .locator('.ant-select-dropdown:visible .ant-select-item', { hasText: 'English' })
    .click();
  await expect(sessionsTitle).toContainText(enTitle);
  // Close the popover again so it cannot cover other controls.
  await page.keyboard.press('Escape');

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
