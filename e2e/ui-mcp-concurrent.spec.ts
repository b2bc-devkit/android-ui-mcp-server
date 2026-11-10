import { expect, test } from '@playwright/test';
import { closeUi, connectUi, mcpCall, showDockSection } from './helpers.js';

test('UI is responsive while an MCP TCP client holds a session', async () => {
  test.setTimeout(60_000);
  const { browser, page } = await connectUi();
  // Generous timeout: the bridge-launched Chromium page can take a while to
  // paint when the host is under load from earlier tests in the suite.
  await page.waitForSelector('.section-card:visible', { timeout: 45_000 });

  const [init, toolsList] = (await mcpCall([
    {
      jsonrpc: '2.0',
      id: 1,
      method: 'initialize',
      params: { protocolVersion: '2024-11-05', clientInfo: { name: 'ui-e2e' } },
    },
    { jsonrpc: '2.0', id: 2, method: 'tools/list' },
  ])) as [Record<string, unknown>, Record<string, unknown>];

  expect((init.result as Record<string, unknown>).protocolVersion).toBe('2024-11-05');
  const tools = (toolsList.result as { tools: Array<{ name: string }> }).tools;
  expect(tools.length).toBeGreaterThanOrEqual(1);

  // The UI Tools section lists the same catalogue while the MCP session ran.
  await showDockSection(page, 'tools');
  const toolsCard = page
    .locator('.section-card')
    .filter({ has: page.locator('.ant-card-head-title', { hasText: 'Tools' }) });
  await expect(toolsCard).toHaveCount(1);
  // The Tools card auto-collapses when no tool is in use — expand it so the
  // catalogue rows render.
  if ((await toolsCard.getAttribute('class'))?.includes('is-collapsed')) {
    await toolsCard.locator('.section-collapse-btn').click();
  }
  await expect(toolsCard.getByText(tools[0].name).first()).toBeVisible({ timeout: 10_000 });
  await closeUi(browser);
});
