import { expect, test, type Page } from '@playwright/test';
import {
  closeUi,
  connectUi,
  ensureEnglish,
  ipcJournalAvailable,
  showDockSection,
} from './helpers.js';

/// Full interaction sweep: every tool window is expanded, toggled, and its
/// controls exercised. IPC side effects are verified through the bridge's
/// `__E2E_INVOCATIONS__` journal (populated by the `__TAURI_INTERNALS__`
/// shim in `ui-bridge.ts`); on Windows (real WebView2, native IPC) those
/// journal assertions are skipped.

function watchConsoleErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('console', (msg) => {
    if (msg.type() === 'error') errors.push(msg.text());
  });
  page.on('pageerror', (error) => errors.push(String(error)));
  return errors;
}

function sectionByTitle(page: Page, title: string) {
  return page
    .locator('.section-card')
    .filter({ has: page.locator('.ant-card-head-title', { hasText: title }) });
}

async function uiCommandOperations(page: Page): Promise<string[]> {
  const invocations = (await page.evaluate(
    () =>
      (window as unknown as { __E2E_INVOCATIONS__: { cmd: string; args: unknown }[] })
        .__E2E_INVOCATIONS__,
  )) as { cmd: string; args: { request?: { operation?: string } } }[];
  return invocations
    .filter((inv) => inv.cmd === 'ui_command')
    .map((inv) => inv.args.request?.operation ?? '');
}

test('every section collapses via header click and expands via chevron', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  const errors = watchConsoleErrors(page);
  await ensureEnglish(page);

  // Tabbed panels keep inactive sections mounted but hidden — activate each
  // section's tab before toggling its card.
  const ids = (
    await page
      .locator('.section-card')
      .evaluateAll((cards) => cards.map((c) => c.getAttribute('data-section-id')))
  ).filter((id): id is string => id != null);
  expect(ids.length).toBeGreaterThanOrEqual(9);

  /* oxlint-disable no-await-in-loop -- sections toggled one at a time on purpose */
  for (const id of ids) {
    await showDockSection(page, id);
    const card = page.locator(`.section-card[data-section-id="${id}"]`);
    const wasCollapsed = (await card.getAttribute('class'))?.includes('is-collapsed') ?? false;

    // Header click (on the title, not the actions area) toggles. Bounded
    // action timeout so a stalled actionability check surfaces the id.
    await card.locator('.ant-card-head-title').click({ timeout: 10_000 });
    const nowCollapsed = (await card.getAttribute('class'))?.includes('is-collapsed') ?? false;
    expect(nowCollapsed, `section ${id} header click should toggle`).toBe(!wasCollapsed);

    // Chevron button toggles back.
    await card.locator('.section-collapse-btn').click({ timeout: 10_000 });
    const restored = (await card.getAttribute('class'))?.includes('is-collapsed') ?? false;
    expect(restored, `section ${id} chevron click should toggle back`).toBe(wasCollapsed);
  }
  /* oxlint-enable no-await-in-loop */

  expect(errors, `console errors: ${errors.join('\n')}`).toHaveLength(0);
  await closeUi(browser);
});

test('diagnostics controls: auto-scroll switch, log filter dropdown, clear log', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  const errors = watchConsoleErrors(page);
  await ensureEnglish(page);

  await showDockSection(page, 'diagnostics');
  const diag = sectionByTitle(page, 'Diagnostics');
  await expect(diag).toHaveCount(1);
  if ((await diag.getAttribute('class'))?.includes('is-collapsed')) {
    await diag.locator('.ant-card-head-title').click();
  }

  // The filter row renders the free-text filter input.
  const filterInput = diag.locator('.diagnostics-filter-input input');
  await expect(filterInput).toHaveCount(1);
  await filterInput.fill('definitely-no-such-log-line-xyz');

  // Auto-scroll icon toggle in the header actions flips its accent state.
  const autoScroll = diag.locator('.tool-window-actions button[title="Auto Scroll"]').first();
  const before = (await autoScroll.getAttribute('class')) ?? '';
  await autoScroll.click();
  await expect
    .poll(async () => ((await autoScroll.getAttribute('class')) ?? '').includes('is-accent'))
    .toBe(!before.includes('is-accent'));
  await autoScroll.click();
  await expect
    .poll(async () => ((await autoScroll.getAttribute('class')) ?? '').includes('is-accent'))
    .toBe(before.includes('is-accent'));

  // Log filter dropdown opens and toggles a level.
  const filterBtn = diag.getByRole('button', { name: /\(\d\/5\)/ }).first();
  await filterBtn.click();
  const dropdown = page.locator('.ant-dropdown:visible');
  await expect(dropdown).toHaveCount(1);
  const infoCheckbox = dropdown.locator('.log-filter-checkbox-info');
  await expect(infoCheckbox).toHaveCount(1);
  await infoCheckbox.click();
  await page.keyboard.press('Escape');

  // Clear the text filter again so the stream is unfiltered.
  await filterInput.fill('');

  // Clear + copy icon buttons are wired (clear is a local buffer reset — safe).
  await diag.locator('.tool-window-actions button[title="Clear Log"]').click();
  await diag.locator('.tool-window-actions button[title="Copy Log"]').click();

  // The word-wrapping DOM log stream renders (replacing the xterm console).
  await expect(diag.locator('.log-stream')).toHaveCount(1);

  expect(errors, `console errors: ${errors.join('\n')}`).toHaveLength(0);
  await closeUi(browser);
});

test('tools section lists catalogue and expanding a tool fetches docs over IPC', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  const errors = watchConsoleErrors(page);
  await ensureEnglish(page);

  await showDockSection(page, 'tools');
  const tools = sectionByTitle(page, 'Tools');
  await expect(tools).toHaveCount(1);
  if ((await tools.getAttribute('class'))?.includes('is-collapsed')) {
    await tools.locator('.ant-card-head-title').click();
  }

  // The real backend catalogue has 83 tools — wait for rows to render.
  const items = tools.locator('.ant-collapse-item');
  await expect(items.first()).toBeVisible({ timeout: 10_000 });
  expect(await items.count()).toBeGreaterThan(50);

  // Expand the first tool → triggers tools.docs IPC fetch.
  await items.first().locator('.ant-collapse-header').click();
  if (ipcJournalAvailable) {
    await expect
      .poll(async () => (await uiCommandOperations(page)).includes('tools.docs'), {
        timeout: 5_000,
      })
      .toBe(true);
  }

  // The expanded panel shows content (markdown docs or fallback) — not a crash.
  await expect(tools.locator('.ant-collapse-item-active').first()).toHaveCount(1);
  await expect(tools.locator('.tool-md-description').first()).toBeVisible({ timeout: 10_000 });

  expect(errors, `console errors: ${errors.join('\n')}`).toHaveLength(0);
  await closeUi(browser);
});

test('setup section detects MCP clients via IPC when expanded', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  const errors = watchConsoleErrors(page);
  await ensureEnglish(page);

  await showDockSection(page, 'setup');
  const setup = sectionByTitle(page, 'Setup Android MCP Server');
  await expect(setup).toHaveCount(1);
  if ((await setup.getAttribute('class'))?.includes('is-collapsed')) {
    await setup.locator('.ant-card-head-title').click();
  }

  if (ipcJournalAvailable) {
    await expect
      .poll(async () => (await uiCommandOperations(page)).includes('setup.detect'), {
        timeout: 10_000,
      })
      .toBe(true);
  }

  // Client cards or the empty/loading state render.
  await expect(
    setup.locator('.setup-client-card, .setup-group, .ant-skeleton, .ant-typography').first(),
  ).toBeVisible({ timeout: 10_000 });

  expect(errors, `console errors: ${errors.join('\n')}`).toHaveLength(0);
  await closeUi(browser);
});

test('about section lazy-loads the markdown renderer', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  const errors = watchConsoleErrors(page);
  await ensureEnglish(page);

  await showDockSection(page, 'about');
  const about = sectionByTitle(page, 'About this app');
  await expect(about).toHaveCount(1);
  if ((await about.getAttribute('class'))?.includes('is-collapsed')) {
    await about.locator('.ant-card-head-title').click();
  }

  // Either the rendered README markdown or the unavailable fallback shows.
  await expect(
    about.locator('.tool-window-body .info-readme, .tool-window-body .ant-typography').first(),
  ).toBeVisible({ timeout: 10_000 });

  expect(errors, `console errors: ${errors.join('\n')}`).toHaveLength(0);
  await closeUi(browser);
});

test('emulators refresh button dispatches IPC', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  const errors = watchConsoleErrors(page);
  await ensureEnglish(page);

  await showDockSection(page, 'emulators');
  const emulators = sectionByTitle(page, 'Emulators');
  await expect(emulators).toHaveCount(1);
  if ((await emulators.getAttribute('class'))?.includes('is-collapsed')) {
    await emulators.locator('.ant-card-head-title').click();
  }

  const refreshBtn = emulators.locator('.tool-window-actions button[title="Refresh"]');
  await expect(refreshBtn).toBeVisible();
  if (ipcJournalAvailable) {
    const invocationsBefore = (await uiCommandOperations(page)).filter(
      (op) => op === 'emulators.refresh',
    ).length;
    await refreshBtn.click();
    await expect
      .poll(async () => {
        return (await uiCommandOperations(page)).filter((op) => op === 'emulators.refresh')
          .length;
      })
      .toBeGreaterThan(invocationsBefore);
  } else {
    await refreshBtn.click();
  }

  expect(errors, `console errors: ${errors.join('\n')}`).toHaveLength(0);
  await closeUi(browser);
});

test('wizard section renders a step card', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  const errors = watchConsoleErrors(page);
  await ensureEnglish(page);

  await showDockSection(page, 'wizard');
  const wizard = sectionByTitle(page, 'Connect to device');
  await expect(wizard).toHaveCount(1);
  if ((await wizard.getAttribute('class'))?.includes('is-collapsed')) {
    await wizard.locator('.ant-card-head-title').click();
  }

  // Whatever phase the backend is in, a wizard step card or status content renders.
  await expect(
    wizard.locator('.tool-window-body .step-card, .tool-window-body .ant-alert, .tool-window-body .ant-spin').first(),
  ).toBeVisible({ timeout: 10_000 });

  expect(errors, `console errors: ${errors.join('\n')}`).toHaveLength(0);
  await closeUi(browser);
});

test('live preview shows tab bar, stage and empty state', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  const errors = watchConsoleErrors(page);
  await ensureEnglish(page);

  const preview = sectionByTitle(page, 'Live Preview');
  await expect(preview).toHaveCount(1);
  if ((await preview.getAttribute('class'))?.includes('is-collapsed')) {
    await preview.locator('.ant-card-head-title').click();
  }

  await expect(preview.locator('.live-preview-tabbar')).toHaveCount(1);
  await expect(preview.locator('.live-preview-stage')).toHaveCount(1);

  // Without a connected device the stage shows the empty state; the
  // floating hardware dock only appears once a stream is live.
  await expect(preview.locator('.live-preview-empty')).toHaveCount(1);
  await expect(preview.locator('.live-preview-dock')).toHaveCount(0);

  expect(errors, `console errors: ${errors.join('\n')}`).toHaveLength(0);
  await closeUi(browser);
});

test('kebab menus open dropdown on emulator/session rows when present', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  const errors = watchConsoleErrors(page);
  await ensureEnglish(page);

  // Device/session rows live in the Emulators and Connected Devices tabs.
  await showDockSection(page, 'emulators');
  await showDockSection(page, 'sessions');

  const rows = page.locator(
    '.device-row button[aria-label="More actions"], .session-row button[aria-label="More actions"]',
  );
  const rowCount = await rows.count();
  if (rowCount === 0) {
    // No devices on this host — the kebab path is covered on machines with AVDs.
    await closeUi(browser);
    return;
  }
  await rows.first().click();
  await expect(page.locator('.ant-dropdown:visible .ant-dropdown-menu')).toHaveCount(1);
  await page.keyboard.press('Escape');

  expect(errors, `console errors: ${errors.join('\n')}`).toHaveLength(0);
  await closeUi(browser);
});
