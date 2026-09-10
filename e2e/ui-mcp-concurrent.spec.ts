import { expect, test } from '@playwright/test';
import { connectUi, mcpCall } from './helpers.js';

test('UI is responsive while an MCP TCP client holds a session', async () => {
  test.setTimeout(60_000);
  const { page } = await connectUi();
  await page.waitForSelector('.section-card', { timeout: 15_000 });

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
});
