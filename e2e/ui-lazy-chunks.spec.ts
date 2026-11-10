import { expect, test } from '@playwright/test';
import { closeUi, connectUi, showDockSection } from './helpers.js';

test('heavy sections are split into lazy chunks', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

  const resourceNames = () =>
    page.evaluate(() =>
      (performance.getEntriesByType('resource') as PerformanceResourceTiming[]).map((e) => e.name),
    );

  // Collapsed sections don't render children, so their lazy imports never
  // fire. Expand every collapsed card (e.g. Tools auto-collapses when no tool
  // is in use) so MarkdownRenderer mounts inside AboutSection/ToolsList.
  // Tabbed panels keep inactive sections mounted but hidden — activate each
  // section's tab before its collapse toggle can be clicked.
  const sectionIds = (
    await page
      .locator('.section-card')
      .evaluateAll((cards) => cards.map((c) => c.getAttribute('data-section-id')))
  ).filter((id): id is string => id != null);

  /* oxlint-disable no-await-in-loop -- tabs toggled one at a time on purpose */
  for (const id of sectionIds) {
    await showDockSection(page, id);
    const card = page.locator(`.section-card[data-section-id="${id}"]`);
    if ((await card.getAttribute('class'))?.includes('is-collapsed')) {
      await card.locator('.section-collapse-btn').click();
      await expect(card).not.toHaveClass(/is-collapsed/);
    }
  }
  /* oxlint-enable no-await-in-loop */
  await expect(page.locator('.section-card.is-collapsed')).toHaveCount(0);

  // The lazy chunk URLs become resource entries once the Suspense boundaries
  // resolve.
  await expect
    .poll(async () => {
      const names = await resourceNames();
      return ['LivePreviewSection-', 'XtermConsole-', 'MarkdownRenderer-'].every((needle) =>
        names.some((n) => n.includes(needle)),
      );
    }, { timeout: 15_000 })
    .toBe(true);

  const names = await resourceNames();
  const indexChunk = names.find((n) => /index-[^/]+\.js$/.test(n));
  expect(indexChunk).toBeTruthy();
  for (const needle of ['LivePreviewSection-', 'XtermConsole-', 'MarkdownRenderer-']) {
    expect(indexChunk, `index chunk ${indexChunk} must not contain ${needle}`).not.toContain(
      needle,
    );
  }

  // The xterm console Suspense fallback must be gone once the chunk resolved.
  await expect(page.locator('.xterm-console-placeholder')).toHaveCount(0, { timeout: 10_000 });
  await closeUi(browser);
});
