import { expect, test, type Page } from '@playwright/test';
import { closeUi, connectUi, resetDockLayout } from './helpers.js';

/// IntelliJ-style dock tests: every tool window is draggable by its title
/// and dockable into the left/right/top/bottom edge zones or the center.
/// Synthetic HTML5 drag events are dispatched against the real components —
/// the drop-zone overlay mounts on `dragstart` and the drop applies the
/// persisted layout change.

const section = (page: Page, id: string) =>
  page.locator(`.section-card[data-section-id="${id}"]`);

const sectionTitle = (page: Page, id: string) =>
  page.locator(`.section-card[data-section-id="${id}"] .tool-window-title`);

async function dockDrag(page: Page, sectionId: string, zone: string): Promise<void> {
  const dataTransfer = await page.evaluateHandle(() => new DataTransfer());
  await sectionTitle(page, sectionId).dispatchEvent('dragstart', { dataTransfer });
  const dropZone = page.locator(`.dock-zone-${zone}`);
  await dropZone.waitFor({ state: 'visible', timeout: 5_000 });
  await dropZone.dispatchEvent('dragover', { dataTransfer });
  await dropZone.dispatchEvent('drop', { dataTransfer });
  await sectionTitle(page, sectionId).dispatchEvent('dragend', { dataTransfer });
}

test.describe('dockable tool windows', () => {
  // Each test starts from, and leaves behind, the default layout.
  const resetLayout = async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card', { timeout: 15_000 });
    await resetDockLayout(page);
    await closeUi(browser);
  };
  test.beforeEach(resetLayout);
  test.afterAll(resetLayout);

  test('section titles are drag handles and the overlay shows edge zones', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card', { timeout: 15_000 });

    // Every rendered tool window exposes a draggable title.
    const titles = page.locator('.section-card .tool-window-title.is-draggable');
    await expect(titles.first()).toBeVisible();
    expect(await titles.count()).toBeGreaterThanOrEqual(9);

    // Starting a drag dims the section and reveals all five drop zones.
    const dataTransfer = await page.evaluateHandle(() => new DataTransfer());
    await sectionTitle(page, 'tools').dispatchEvent('dragstart', { dataTransfer });
    await expect(page.locator('.dock-overlay')).toBeVisible();
    await Promise.all(
      ['left', 'right', 'top', 'bottom', 'center'].map((zone) =>
        expect(page.locator(`.dock-zone-${zone}`)).toBeVisible(),
      ),
    );
    await expect(section(page, 'tools')).toHaveClass(/is-dragging/);

    // Cancelling (dragend) hides the overlay again.
    await sectionTitle(page, 'tools').dispatchEvent('dragend', { dataTransfer });
    await expect(page.locator('.dock-overlay')).toHaveCount(0);
    await closeUi(browser);
  });

  test('drag a left-column section to the right edge', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card', { timeout: 15_000 });

    await dockDrag(page, 'tools', 'right');

    await expect(page.locator('.dock-panel-right')).toHaveCount(1);
    await expect(page.locator('.dock-panel-right .section-card[data-section-id="tools"]')).toHaveCount(1);
    await expect(page.locator('.pane-left .section-card[data-section-id="tools"]')).toHaveCount(0);
    await closeUi(browser);
  });

  test('drag the diagnostics pane to the bottom edge', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card', { timeout: 15_000 });

    await dockDrag(page, 'diagnostics', 'bottom');

    await expect(page.locator('.dock-panel-bottom')).toHaveCount(1);
    await expect(
      page.locator('.dock-panel-bottom .section-card[data-section-id="diagnostics"]'),
    ).toHaveCount(1);
    // The center still hosts the live preview.
    await expect(page.locator('.pane-right .section-card[data-section-id="livePreview"]')).toHaveCount(1);
    await closeUi(browser);
  });

  test('drag a section to the top edge and back to the left', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card', { timeout: 15_000 });

    await dockDrag(page, 'emulators', 'top');
    await expect(page.locator('.dock-panel-top')).toHaveCount(1);
    await expect(page.locator('.dock-panel-top .section-card[data-section-id="emulators"]')).toHaveCount(1);

    // …and back to the left edge restores the default column.
    await dockDrag(page, 'emulators', 'left');
    await expect(page.locator('.dock-panel-top')).toHaveCount(0);
    await expect(page.locator('.pane-left .section-card[data-section-id="emulators"]')).toHaveCount(1);
    await closeUi(browser);
  });

  test('left zone collapses to its icon strip and expands back', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card', { timeout: 15_000 });

    // The edge strip is always visible, one icon per docked section.
    const strip = page.locator('.dock-strip-left');
    await expect(strip).toHaveCount(1);
    expect(await strip.locator('.dock-strip-btn').count()).toBeGreaterThanOrEqual(8);
    await expect(page.locator('.pane-left')).toHaveCount(1);

    // Clicking a strip icon while expanded collapses the zone to the strip.
    await page.locator('[data-testid="dock-strip-tools"]').click();
    await expect(page.locator('.pane-left')).toHaveCount(0);
    await expect(strip).toHaveCount(1);
    await expect(strip).toHaveClass(/is-collapsed/);

    // Clicking again restores the column and expands that section.
    await page.locator('[data-testid="dock-strip-tools"]').click();
    await expect(page.locator('.pane-left')).toHaveCount(1);
    await expect(page.locator('.pane-left .section-card[data-section-id="tools"]')).toHaveCount(1);
    await expect(
      page.locator('.pane-left .section-card[data-section-id="tools"]'),
    ).not.toHaveClass(/is-collapsed/);
    await closeUi(browser);
  });

  test('right zone strip toggles the docked column', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card', { timeout: 15_000 });

    await dockDrag(page, 'about', 'right');
    await expect(page.locator('.dock-panel-right')).toHaveCount(1);
    const strip = page.locator('.dock-strip-right');
    await expect(strip).toHaveCount(1);

    // Collapse to strip, then expand again via the icon.
    await page.locator('[data-testid="dock-strip-about"]').click();
    await expect(page.locator('.dock-panel-right')).toHaveCount(0);
    await expect(strip).toHaveClass(/is-collapsed/);
    await page.locator('[data-testid="dock-strip-about"]').click();
    await expect(page.locator('.dock-panel-right')).toHaveCount(1);
    await closeUi(browser);
  });

  test('dock layout persists across reloads', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card', { timeout: 15_000 });

    await dockDrag(page, 'about', 'right');
    await expect(page.locator('.dock-panel-right')).toHaveCount(1);

    await page.reload();
    await page.waitForSelector('.section-card', { timeout: 15_000 });
    await expect(page.locator('.dock-panel-right .section-card[data-section-id="about"]')).toHaveCount(1);
    await closeUi(browser);
  });
});
