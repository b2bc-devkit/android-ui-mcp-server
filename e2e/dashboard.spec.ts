import { expect, test } from '@playwright/test';
import { getBaseUrl } from './helpers.js';

const titlePattern = /Android UI MCP Server/;
const socketConnectedPattern = /Socket: connected/;

test.describe('Admin dashboard', () => {
  test('loads without console errors', async ({ page }) => {
    const consoleErrors: string[] = [];
    page.on('console', (message) => {
      if (message.type() === 'error') {
        consoleErrors.push(message.text());
      }
    });

    const baseUrl = getBaseUrl();
    await page.goto(baseUrl, { waitUntil: 'networkidle' });

    await expect(page).toHaveTitle(titlePattern);
    expect(consoleErrors).toHaveLength(0);
  });

  test('renders the header and main sections', async ({ page }) => {
    const baseUrl = getBaseUrl();
    await page.goto(baseUrl, { waitUntil: 'networkidle' });

    await expect(page.getByText('Android UI MCP Server').first()).toBeVisible();
    await expect(page.getByText('Connect to device').first()).toBeVisible();
    await expect(page.getByText('AI Agents').first()).toBeVisible();
    await expect(page.getByText('Tools').first()).toBeVisible();
    await expect(page.getByText('Diagnostics').first()).toBeVisible();
  });

  test('socket connects and shows connected state', async ({ page }) => {
    const baseUrl = getBaseUrl();
    await page.goto(baseUrl, { waitUntil: 'networkidle' });

    await expect(page.getByText(socketConnectedPattern).first()).toBeVisible({
      timeout: 15_000,
    });
  });
});
