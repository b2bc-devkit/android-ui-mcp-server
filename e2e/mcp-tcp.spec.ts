import net from 'node:net';
import { expect, test } from '@playwright/test';
import { getDiscovery, mcpCall, type McpRequest } from './helpers.js';


test('MCP TCP session performs handshake, lists tools and calls a tool', async () => {
  const discovery = getDiscovery();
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

  const [init, tools, call] = (await mcpCall(requests, discovery)) as [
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

  const toolOutput = JSON.parse(callResult.content[0].text) as {
    success: boolean;
  };
  expect(typeof toolOutput.success).toBe('boolean');
});

test('MCP TCP rejects wrong token', async () => {
  const discovery = getDiscovery();
  await new Promise<void>((resolve, reject) => {
    const socket = new net.Socket();
    socket.setTimeout(5_000);
    socket.setEncoding('utf8');
    socket.on('error', () => resolve()); // expected - host drops connection
    socket.on('timeout', () => {
      socket.destroy();
      reject(new Error('expected connection drop, got timeout'));
    });
    socket.connect(discovery.port, '127.0.0.1', () => {
      const hello = {
        type: 'android-mcp-proxy',
        protocolVersion: discovery.protocolVersion,
        pid: discovery.pid,
        instanceId: discovery.instanceId,
        token: 'wrong-token',
      };
      socket.write(`${JSON.stringify(hello)}\n`);
    });
    socket.on('close', () => resolve());
  });
});

test('MCP TCP rejects wrong instanceId', async () => {
  const discovery = getDiscovery();
  await new Promise<void>((resolve, reject) => {
    const socket = new net.Socket();
    socket.setTimeout(5_000);
    socket.setEncoding('utf8');
    socket.on('error', () => resolve()); // expected - host drops connection
    socket.on('timeout', () => {
      socket.destroy();
      reject(new Error('expected connection drop, got timeout'));
    });
    socket.connect(discovery.port, '127.0.0.1', () => {
      const hello = {
        type: 'android-mcp-proxy',
        protocolVersion: discovery.protocolVersion,
        pid: discovery.pid,
        instanceId: 'wrong-instance-id',
        token: discovery.token,
      };
      socket.write(`${JSON.stringify(hello)}\n`);
    });
    socket.on('close', () => resolve());
  });
});
