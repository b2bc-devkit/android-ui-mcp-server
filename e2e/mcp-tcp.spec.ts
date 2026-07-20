import net from 'node:net';
import { expect, test } from '@playwright/test';
import { getMcpPort } from './helpers.js';

interface McpRequest {
  jsonrpc: '2.0';
  id: number;
  method: string;
  params?: Record<string, unknown>;
}

function mcpCall(port: number, requests: McpRequest[]): Promise<Record<string, unknown>[]> {
  return new Promise((resolve, reject) => {
    const socket = new net.Socket();
    let buffer = '';
    const responses: Record<string, unknown>[] = [];

    socket.setTimeout(10_000);
    socket.setEncoding('utf8');

    socket.on('error', reject);
    socket.on('timeout', () => {
      socket.destroy();
      reject(new Error('MCP TCP request timed out'));
    });

    socket.connect(port, '127.0.0.1', () => {
      for (const request of requests) {
        socket.write(`${JSON.stringify(request)}\n`);
      }
    });

    socket.on('data', (chunk: string) => {
      buffer += chunk;
      const lines = buffer.split('\n');
      buffer = lines.pop() ?? '';

      for (const line of lines) {
        const trimmed = line.trim();
        if (!trimmed) {
          continue;
        }
        try {
          responses.push(JSON.parse(trimmed) as Record<string, unknown>);
        } catch {
          // Ignore non-JSON chunks; the daemon only emits JSON lines.
        }
        if (responses.length === requests.length) {
          socket.end();
          resolve(responses);
          return;
        }
      }
    });

    socket.on('close', () => {
      if (responses.length !== requests.length) {
        reject(new Error('MCP TCP connection closed before all responses were received'));
      }
    });
  });
}

test('MCP TCP session performs handshake, lists tools and calls a tool', async () => {
  const port = getMcpPort();
  const requests: McpRequest[] = [
    {
      jsonrpc: '2.0',
      id: 1,
      method: 'initialize',
      params: {
        protocolVersion: '2024-11-05',
        clientInfo: { name: 'playwright-test' },
      },
    },
    { jsonrpc: '2.0', id: 2, method: 'tools/list' },
    {
      jsonrpc: '2.0',
      id: 3,
      method: 'tools/call',
      params: { name: 'adb_devices', arguments: {} },
    },
  ];

  const [init, tools, call] = (await mcpCall(port, requests)) as [
    Record<string, unknown>,
    Record<string, unknown>,
    Record<string, unknown>,
  ];

  const initResult = init.result as Record<string, unknown>;
  expect(initResult).toBeDefined();
  expect(initResult.protocolVersion).toBe('2024-11-05');
  expect((initResult.serverInfo as Record<string, string>).name).toBe('android-ui-mcp-server');

  const toolsResult = tools.result as { tools: Array<Record<string, unknown>> };
  expect(toolsResult.tools.length).toBe(82);

  const callResult = call.result as { content: Array<{ text: string }> };
  expect(callResult).toBeDefined();
  expect(Array.isArray(callResult.content)).toBe(true);

  const toolOutput = JSON.parse(callResult.content[0].text) as { success: boolean };
  expect(typeof toolOutput.success).toBe('boolean');
});
