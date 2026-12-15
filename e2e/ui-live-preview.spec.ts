import { expect, test } from '@playwright/test';
import { closeUi, connectUi } from './helpers.js';

test('live preview card renders empty state without a device', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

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

  // The compact "+" button opens a device-picker dropdown; with no
  // device attached it lists the no-devices empty state.
  const addButton = card.locator('.live-preview-add');
  await expect(addButton).toHaveCount(1);
  await expect(addButton).toHaveAttribute('aria-label', 'New live preview');
  await addButton.click();
  // Earlier tests may leave a stale hidden dropdown in the DOM — scope to
  // the visible one.
  await expect(page.locator('.ant-dropdown-menu:visible')).toContainText(
    'No connected devices. Connect a device or start an emulator to preview it here.',
  );
  await closeUi(browser);
});
