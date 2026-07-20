import { expect, test } from '@playwright/test';
import { getBaseUrl } from './helpers.js';

test.describe('REST API', () => {
  test('/health returns ok with version', async ({ request }) => {
    const baseUrl = getBaseUrl();
    const response = await request.get(`${baseUrl}/health`);

    expect(response.status()).toBe(200);

    const body = (await response.json()) as {
      status: string;
      version: string;
      uptimeMs: number;
    };
    expect(body.status).toBe('ok');
    expect(body.version).toBe('3.0.0');
    expect(body.uptimeMs).toBeGreaterThanOrEqual(0);
  });

  test('/status returns a valid snapshot', async ({ request }) => {
    const baseUrl = getBaseUrl();
    const response = await request.get(`${baseUrl}/status`);

    expect(response.status()).toBe(200);

    const body = (await response.json()) as Record<string, unknown>;
    expect(body).toHaveProperty('phase');
    expect(body).toHaveProperty('activeSessions');
    expect(body).toHaveProperty('activeTools');
    expect(Array.isArray(body.activeSessions)).toBe(true);
    expect(Array.isArray(body.activeTools)).toBe(true);
  });

  test('/bootstrap returns initial UI payload', async ({ request }) => {
    const baseUrl = getBaseUrl();
    const response = await request.get(`${baseUrl}/bootstrap`);

    expect(response.status()).toBe(200);

    const body = (await response.json()) as {
      qrImageDataUrl: string;
      serviceName: string;
      diagnostics: Record<string, unknown>;
    };
    expect(typeof body.qrImageDataUrl).toBe('string');
    expect(body.serviceName).toBe('android-ui-mcp-server');
    expect(body.diagnostics).toBeDefined();
  });

  test('/tools lists all 82 MCP tools', async ({ request }) => {
    const baseUrl = getBaseUrl();
    const response = await request.get(`${baseUrl}/tools`);

    expect(response.status()).toBe(200);

    const body = (await response.json()) as {
      success: boolean;
      tools: Array<{ name: string; description: string }>;
    };
    expect(body.success).toBe(true);
    expect(Array.isArray(body.tools)).toBe(true);
    expect(body.tools.length).toBe(82);

    for (const tool of body.tools) {
      expect(typeof tool.name).toBe('string');
      expect(typeof tool.description).toBe('string');
    }
  });

  test('/tools/{name}/docs returns markdown for a known tool', async ({ request }) => {
    const baseUrl = getBaseUrl();
    const response = await request.get(`${baseUrl}/tools/adb_devices/docs`);

    expect(response.status()).toBe(200);

    const body = await response.text();
    expect(body).toContain('adb_devices');
    expect(body).toContain('```json');
  });

  test('/setup/detect returns installed clients', async ({ request }) => {
    const baseUrl = getBaseUrl();
    const response = await request.get(`${baseUrl}/setup/detect`);

    expect(response.status()).toBe(200);

    const body = (await response.json()) as Array<{
      id: string;
      displayName: string;
      installed: boolean;
    }>;
    expect(Array.isArray(body)).toBe(true);

    for (const client of body) {
      expect(typeof client.id).toBe('string');
      expect(typeof client.displayName).toBe('string');
      expect(typeof client.installed).toBe('boolean');
    }
  });

  test('/readme serves localized markdown', async ({ request }) => {
    const baseUrl = getBaseUrl();
    const response = await request.get(`${baseUrl}/readme`);

    expect(response.status()).toBe(200);

    const body = await response.text();
    expect(body.length).toBeGreaterThan(0);
    expect(body.startsWith('#')).toBe(true);
  });

  test('/emulators returns an avds array', async ({ request }) => {
    const baseUrl = getBaseUrl();
    const response = await request.get(`${baseUrl}/emulators`);

    expect(response.status()).toBe(200);

    const body = (await response.json()) as {
      success: boolean;
      avds?: unknown[];
      error?: string;
    };
    expect(typeof body.success).toBe('boolean');

    if (body.success) {
      expect(Array.isArray(body.avds)).toBe(true);
    } else {
      expect(typeof body.error).toBe('string');
    }
  });

  test('POST /wizard/transport updates state', async ({ request }) => {
    const baseUrl = getBaseUrl();
    const response = await request.post(`${baseUrl}/wizard/transport`, {
      data: { transport: 'usb' },
    });

    expect(response.status()).toBe(200);

    const body = (await response.json()) as { success: boolean; transport: string };
    expect(body.success).toBe(true);
    expect(body.transport).toBe('usb');
  });

  test('POST /control/log/clear returns success', async ({ request }) => {
    const baseUrl = getBaseUrl();
    const response = await request.post(`${baseUrl}/control/log/clear`);

    expect(response.status()).toBe(200);

    const body = (await response.json()) as { success: boolean };
    expect(body.success).toBe(true);
  });
});
