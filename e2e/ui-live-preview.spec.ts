import { expect, test } from '@playwright/test';
import { closeUi, connectUi } from './helpers.js';

test('live preview card renders empty state without a device', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  await page.waitForSelector('.section-card', { timeout: 15_000 });

  const card = page
    .locator('.section-card')
    .filter({ has: page.locator('.ant-card-head-title', { hasText: 'Live Preview' }) });
  await expect(card).toHaveCount(1);

  // The lazily-loaded section must resolve (no antd loading skeleton left).
  await expect(card.locator('.ant-card-loading')).toHaveCount(0, { timeout: 10_000 });

  // With no device attached the stage shows the empty-state text.
  await expect(
    card.locator('.live-preview-stage').getByText(
      'No connected devices. Connect a device or start an emulator to preview it here.',
    ),
  ).toBeVisible();

  // The device Select is present with the 'Select device' placeholder.
  await expect(card.locator('.ant-select')).toHaveCount(1);
  await expect(card.locator('.ant-select-placeholder')).toContainText('Select device');
  await closeUi(browser);
});
