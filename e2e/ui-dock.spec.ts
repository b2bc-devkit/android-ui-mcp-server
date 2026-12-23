import { expect, test, type Locator, type Page } from '@playwright/test';
import { closeUi, connectUi, resetDockLayout, showDockSection } from './helpers.js';

/// IntelliJ-style dock tests: every tool window is draggable by its title
/// and dockable into one of the four tabbed corner panels or the center.
/// Each panel shows at most one section at a time — the edge icon strips
/// open, switch and hide tool islands. Docking is a custom pointer-event
/// drag (WebView2 never dispatches DOM drop events for real HTML5 drags), so
/// tests use the real mouse: pointerdown arms the drag, crossing the
/// threshold mounts the
/// drop overlays and the release position resolves the drop.

const section = (page: Page, id: string) =>
  page.locator(`.section-card[data-section-id="${id}"]`);

const sectionTitle = (page: Page, id: string) =>
  page.locator(`.section-card[data-section-id="${id}"] .tool-window-title`);

const center = async (l: Locator) => {
  const b = await l.boundingBox();
  if (b == null) throw new Error('dock drag endpoint not visible');
  return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
};

async function expectBottomDocked(card: Locator, panel: Locator): Promise<void> {
  const cardBox = await card.boundingBox();
  const panelBox = await panel.boundingBox();
  if (cardBox == null || panelBox == null) throw new Error('collapsed section or host panel not visible');
  expect(
    Math.abs(cardBox.y + cardBox.height - (panelBox.y + panelBox.height)),
  ).toBeLessThanOrEqual(1);
}

/// Drags `source` (section title or strip icon) onto `target`.
async function dragTo(page: Page, source: Locator, target: Locator): Promise<void> {
  const s = await center(source);
  const t = await center(target);
  await page.mouse.move(s.x, s.y);
  await page.mouse.down();
  await page.mouse.move(t.x, t.y, { steps: 12 });
  await page.mouse.up();
}

async function dockDrag(page: Page, sectionId: string, zone: string): Promise<void> {
  // The title is only grabbable while the section is the panel's visible tab.
  await showDockSection(page, sectionId);
  const target =
    zone === 'center' ? page.locator('.pane-right') : page.locator(`.dock-panel-${zone}`);
  await dragTo(page, sectionTitle(page, sectionId), target);
}

test.describe('dockable tool windows', () => {
  // Each test starts from, and leaves behind, the default layout.
  const resetLayout = async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });
    await resetDockLayout(page);
    await closeUi(browser);
  };
  test.beforeEach(resetLayout);
  test.afterAll(resetLayout);

  test('section titles are drag handles and each panel shows a drop overlay', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

    // Every rendered tool window exposes a draggable title — including
    // inactive tabs, which stay mounted inside their panel.
    const titles = page.locator('.section-card .tool-window-title.is-draggable');
    await expect(
      page.locator('.section-card:visible .tool-window-title.is-draggable').first(),
    ).toBeVisible();
    expect(await titles.count()).toBeGreaterThanOrEqual(9);

    // Starting a drag dims the section, shows the ghost, mounts one drop
    // overlay inside each of the four corner panels and switches the cursor
    // to the four-direction move arrow (documentElement class).
    await showDockSection(page, 'tools');
    const s = await center(sectionTitle(page, 'tools'));
    await page.mouse.move(s.x, s.y);
    await page.mouse.down();
    await page.mouse.move(s.x + 60, s.y + 60, { steps: 6 });
    await expect(page.locator('.dock-drag-ghost')).toBeVisible();
    await expect(page.locator('.dock-zone')).toHaveCount(4);
    await expect(section(page, 'tools')).toHaveClass(/is-dragging/);
    expect(
      await page.evaluate(() => document.documentElement.classList.contains('dock-drag-active')),
    ).toBe(true);

    // Each overlay is drawn inside its own panel: its rect stays strictly
    // within the real panel bounds, matching shape and position.
    await Promise.all(
      ['leftTop', 'leftBottom', 'rightTop', 'rightBottom'].map(async (zone) => {
        const zb = await page.locator(`.dock-zone[data-dock-zone="${zone}"]`).boundingBox();
        const pb = await page.locator(`.dock-panel-${zone}`).boundingBox();
        if (zb == null || pb == null) throw new Error(`missing zone/panel for ${zone}`);
        expect(zb.x).toBeGreaterThanOrEqual(pb.x);
        expect(zb.y).toBeGreaterThanOrEqual(pb.y);
        expect(zb.x + zb.width).toBeLessThanOrEqual(pb.x + pb.width);
        expect(zb.y + zb.height).toBeLessThanOrEqual(pb.y + pb.height);
      }),
    );

    // Escape cancels: overlays and ghost disappear, nothing moved.
    await page.keyboard.press('Escape');
    await page.mouse.up();
    await expect(page.locator('.dock-zone')).toHaveCount(0);
    await expect(page.locator('.dock-drag-ghost')).toHaveCount(0);
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="tools"]'),
    ).toBeVisible();
    await closeUi(browser);
  });

  test('strip icons switch the visible tab inside a panel', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

    // Bottom-left panel: Agents is the default tab; About is mounted but
    // hidden — exactly one section is visible per panel.
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="agents"]'),
    ).toBeVisible();
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="about"]'),
    ).toBeHidden();

    // Clicking a strip icon switches the panel's tab.
    await page.locator('[data-testid="dock-strip-about"]').click();
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="about"]'),
    ).toBeVisible();
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="agents"]'),
    ).toBeHidden();
    await expect(
      page.locator('[data-testid="dock-strip-about"]'),
    ).toHaveClass(/is-active/);

    // …and back.
    await page.locator('[data-testid="dock-strip-agents"]').click();
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="agents"]'),
    ).toBeVisible();
    await closeUi(browser);
  });

  test('top-left panel defaults to the connect wizard without devices', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

    // No devices in the e2e environment → wizard is the active top-left tab
    // and Connected Devices stays mounted but hidden.
    await expect(
      page.locator('.dock-panel-leftTop .section-card[data-section-id="wizard"]'),
    ).toBeVisible();
    await expect(
      page.locator('.dock-panel-leftTop .section-card[data-section-id="sessions"]'),
    ).toBeHidden();

    await showDockSection(page, 'sessions');
    await expect(
      page.locator('.dock-panel-leftTop .section-card[data-section-id="sessions"]'),
    ).toBeVisible();
    await closeUi(browser);
  });

  test('collapsed section headers dock to the bottom of their panes', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

    const emulatorsCard = section(page, 'emulators');
    if (!((await emulatorsCard.getAttribute('class')) ?? '').includes('is-collapsed')) {
      await emulatorsCard.locator('.section-collapse-btn').click();
    }
    await expect(emulatorsCard).toHaveClass(/is-collapsed/);
    await expectBottomDocked(emulatorsCard, page.locator('.dock-panel-rightBottom'));

    const previewCard = section(page, 'livePreview');
    if (!((await previewCard.getAttribute('class')) ?? '').includes('is-collapsed')) {
      await previewCard.locator('.section-collapse-btn').click();
    }
    await expect(previewCard).toHaveClass(/is-collapsed/);
    await expectBottomDocked(previewCard, page.locator('.pane-preview'));
    await closeUi(browser);
  });

  test('drag a section to another panel makes it the active tab', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

    await dockDrag(page, 'tools', 'rightTop');

    // The dropped section becomes the visible tab of the target panel; the
    // previous tab (diagnostics) stays mounted but hidden.
    await expect(
      page.locator('.dock-panel-rightTop .section-card[data-section-id="tools"]'),
    ).toBeVisible();
    await expect(
      page.locator('.dock-panel-rightTop .section-card[data-section-id="diagnostics"]'),
    ).toBeHidden();
    // …and it is gone from its old panel.
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="tools"]'),
    ).toHaveCount(0);
    await closeUi(browser);
  });

  test('drag a section to the bottom-left panel and to the center', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

    await dockDrag(page, 'diagnostics', 'leftBottom');
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="diagnostics"]'),
    ).toBeVisible();
    await expect(
      page.locator('.dock-panel-rightTop .section-card[data-section-id="diagnostics"]'),
    ).toHaveCount(0);

    // The center is not tabbed — a dropped section stacks alongside others.
    await dockDrag(page, 'emulators', 'center');
    await expect(
      page.locator('.pane-right .section-card[data-section-id="emulators"]'),
    ).toBeVisible();
    await expect(
      page.locator('.pane-right .section-card[data-section-id="livePreview"]'),
    ).toBeVisible();
    await closeUi(browser);
  });

  test('strip icons drag sections between panels', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

    // Edge icons are draggable too — dragging About's left-strip icon into
    // the right-bottom panel docks it there as the active tab. The drag
    // handle is the plain span wrapping the icon button.
    const aboutIcon = page.locator('.dock-strip-drag:has([data-testid="dock-strip-about"])');
    await dragTo(page, aboutIcon, page.locator('.dock-panel-rightBottom'));
    await expect(
      page.locator('.dock-panel-rightBottom .section-card[data-section-id="about"]'),
    ).toBeVisible();
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="about"]'),
    ).toHaveCount(0);

    // Drag it back by its right-strip icon — same mechanism, other edge.
    await dragTo(page, aboutIcon, page.locator('.dock-panel-leftBottom'));
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="about"]'),
    ).toBeVisible();
    await closeUi(browser);
  });

  test('strip drop slots appear during drag and accept drops', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

    // Grabbing About's icon lights a drop slot under the last icon of every
    // panel group except its own (leftBottom).
    const aboutIcon = page.locator('.dock-strip-drag:has([data-testid="dock-strip-about"])');
    const s = await center(aboutIcon);
    await page.mouse.move(s.x, s.y);
    await page.mouse.down();
    await page.mouse.move(s.x + 30, s.y, { steps: 4 });
    await expect(page.locator('[data-dock-slot="leftTop"]')).toBeVisible();
    await expect(page.locator('[data-dock-slot="rightTop"]')).toBeVisible();
    await expect(page.locator('[data-dock-slot="rightBottom"]')).toBeVisible();
    await expect(page.locator('[data-dock-slot="leftBottom"]')).toHaveCount(0);

    // Hovering the leftTop group lights its slot (and the panel's overlay);
    // releasing there docks the section as the panel's active tab.
    const g = await center(page.locator('[data-dock-group="leftTop"]'));
    await page.mouse.move(g.x, g.y, { steps: 6 });
    await expect(page.locator('[data-dock-slot="leftTop"]')).toHaveClass(/is-target/);
    await expect(page.locator('.dock-zone[data-dock-zone="leftTop"]')).toHaveClass(
      /is-target/,
    );
    await page.mouse.up();
    await expect(
      page.locator('.dock-panel-leftTop .section-card[data-section-id="about"]'),
    ).toBeVisible();

    // Restore the default layout: drop it back on the leftBottom group —
    // any point inside it resolves the zone, the slot included.
    const aboutIcon2 = page.locator('.dock-strip-drag:has([data-testid="dock-strip-about"])');
    await dragTo(page, aboutIcon2, page.locator('[data-dock-group="leftBottom"]'));
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="about"]'),
    ).toBeVisible();
    await closeUi(browser);
  });

  test('active island icon hides only that island, another click restores it', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

    const strip = page.locator('.dock-strip-left');
    await expect(strip).toHaveCount(1);
    // Left strip: top group (wizard, sessions) + bottom group
    // (agents, tools, history, setup, about).
    expect(await strip.locator('.dock-strip-btn').count()).toBeGreaterThanOrEqual(7);
    await expect(page.locator('.pane-left')).toHaveCount(1);
    await expect(page.locator('.dock-panel-leftTop')).toHaveCount(1);

    // Agents is the active bottom-left island — clicking its icon hides only
    // that island. The top-left island and the column itself stay visible.
    await page.locator('[data-testid="dock-strip-agents"]').click();
    await expect(page.locator('.dock-panel-leftBottom')).toHaveCount(0);
    await expect(page.locator('.dock-panel-leftTop')).toHaveCount(1);
    await expect(page.locator('.pane-left')).toHaveCount(1);
    await expect(strip).not.toHaveClass(/is-collapsed/);

    // Activate a known top-left island (the default depends on whether a
    // device is already attached), then hide it too: the now-empty column
    // disappears, but the strip itself stays available and is not marked as
    // a manually collapsed column.
    await showDockSection(page, 'sessions');
    await page.locator('[data-testid="dock-strip-sessions"]').click();
    await expect(page.locator('.dock-panel-leftTop')).toHaveCount(0);
    await expect(page.locator('.pane-left')).toHaveCount(0);
    await expect(strip).toHaveCount(1);
    await expect(strip).not.toHaveClass(/is-collapsed/);

    // Each island restores independently: reopening the top island does not
    // resurrect the hidden bottom one, and clicking Agents then restores
    // only the bottom island.
    await page.locator('[data-testid="dock-strip-sessions"]').click();
    await expect(page.locator('.dock-panel-leftTop')).toHaveCount(1);
    await expect(page.locator('.dock-panel-leftBottom')).toHaveCount(0);
    await expect(page.locator('.pane-left')).toHaveCount(1);
    await page.locator('[data-testid="dock-strip-agents"]').click();
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="agents"]'),
    ).toBeVisible();

    // Clicking another icon switches the bottom-left panel to that island.
    await page.locator('[data-testid="dock-strip-tools"]').click();
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="tools"]'),
    ).toBeVisible();
    await closeUi(browser);
  });

  test('right island strip hides and restores one docked island', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

    await expect(page.locator('.dock-panel-right')).toHaveCount(1);
    const strip = page.locator('.dock-strip-right');
    await expect(strip).toHaveCount(1);
    await expect(page.locator('.dock-panel-rightTop')).toHaveCount(1);

    // Emulators is the active bottom-right island — clicking it hides only
    // the bottom island while Diagnostics in the top island stays visible.
    await page.locator('[data-testid="dock-strip-emulators"]').click();
    await expect(page.locator('.dock-panel-rightBottom')).toHaveCount(0);
    await expect(page.locator('.dock-panel-rightTop')).toHaveCount(1);
    await expect(page.locator('.dock-panel-right')).toHaveCount(1);
    await expect(strip).not.toHaveClass(/is-collapsed/);

    await page.locator('[data-testid="dock-strip-emulators"]').click();
    await expect(
      page.locator('.dock-panel-rightBottom .section-card[data-section-id="emulators"]'),
    ).toBeVisible();
    await closeUi(browser);
  });

  test('topbar shows a restore-default button once the layout is rearranged', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

    const resetBtn = page.locator('[data-testid="reset-dock-layout"]');
    await expect(resetBtn).toHaveCount(0);

    // Rearrange: About into the right column's top panel — the button
    // appears next to the MCP stop button.
    await dockDrag(page, 'about', 'rightTop');
    await expect(resetBtn).toBeVisible();
    await expect(
      page.locator('.dock-panel-rightTop .section-card[data-section-id="about"]'),
    ).toBeVisible();

    // One click restores the default layout — and the button disappears.
    // About is docked back in the bottom-left panel; Agents is that panel's
    // default visible tab.
    await resetBtn.click();
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="about"]'),
    ).toHaveCount(1);
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="agents"]'),
    ).toBeVisible();
    await expect(resetBtn).toHaveCount(0);
    await closeUi(browser);
  });

  test('dock layout and active tabs persist across reloads', async () => {
    const { browser, page } = await connectUi();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

    // Rearrange: About into the right column's top panel, Tools stays in
    // the bottom-left but becomes its active tab.
    await dockDrag(page, 'about', 'rightTop');
    await page.locator('[data-testid="dock-strip-tools"]').click();
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="tools"]'),
    ).toBeVisible();

    await page.reload();
    await page.waitForSelector('.section-card:visible', { timeout: 15_000 });

    // Both the zone assignment and the per-panel tab choice survive.
    await expect(
      page.locator('.dock-panel-rightTop .section-card[data-section-id="about"]'),
    ).toBeVisible();
    await expect(
      page.locator('.dock-panel-leftBottom .section-card[data-section-id="tools"]'),
    ).toBeVisible();
    await closeUi(browser);
  });
});
