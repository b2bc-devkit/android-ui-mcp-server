import { expect, test } from '@playwright/test';
import { closeUi, connectUi } from './helpers.js';

test('heavy sections are split into lazy chunks', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  await page.waitForSelector('.section-card', { timeout: 15_000 });

  const resourceNames = () =>
    page.evaluate(() =>
      (performance.getEntriesByType('resource') as PerformanceResourceTiming[]).map((e) => e.name),
    );

  // Collapsed sections don't render children, so their lazy imports never
  // fire. Expand every collapsed card (e.g. Tools auto-collapses when no tool
  // is in use) so MarkdownRenderer mounts inside AboutSection/ToolsList.
  // Note: always click the *first* remaining collapsed toggle — the locator
  // set shrinks as cards expand, so cached index locators go stale.
  await expect
    .poll(
      async () => {
        const toggle = page
          .locator('.section-card.is-collapsed .section-collapse-btn')
          .first();
        if ((await toggle.count()) > 0) {
          await toggle.click();
        }
        return page.locator('.section-card.is-collapsed').count();
      },
      { timeout: 15_000 },
    )
    .toBe(0);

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
