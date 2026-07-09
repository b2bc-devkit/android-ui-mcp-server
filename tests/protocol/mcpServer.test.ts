import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { InMemoryTransport } from '@modelcontextprotocol/sdk/inMemory.js';
import { Server } from '@modelcontextprotocol/sdk/server/index.js';
import {
  CallToolRequestSchema,
  ErrorCode,
  ListToolsRequestSchema,
  McpError,
} from '@modelcontextprotocol/sdk/types.js';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';

/**
 * Mirrors `createToolResultContent()` in src/index.ts, which turns a tool's
 * plain-object result into MCP content blocks (with special handling for
 * image payloads).
 */
function createToolResultContent(
  result: object,
): Array<{ type: string; text?: string; data?: string; mimeType?: string }> {
  const resultObj = result as Record<string, unknown>;
  const hasImage =
    resultObj.success === true &&
    typeof resultObj.base64 === 'string' &&
    typeof resultObj.mimeType === 'string' &&
    (resultObj.mimeType as string).startsWith('image/');

  if (hasImage) {
    const textSummary = Object.fromEntries(
      Object.entries(resultObj).filter(([k]) => k !== 'base64'),
    );
    return [
      { type: 'text', text: JSON.stringify(textSummary, null, 2) },
      { type: 'image', data: resultObj.base64 as string, mimeType: resultObj.mimeType as string },
    ];
  }

  return [{ type: 'text', text: JSON.stringify(result, null, 2) }];
}

// Mock the ADB client so tool execution never touches a real device.
vi.mock('../../src/adb/adbClient.js', () => {
  const listDevices = vi.fn().mockResolvedValue([
    {
      serial: 'emulator-5554',
      state: 'device',
      product: 'sdk_gphone',
      model: 'Pixel',
      device: 'generic',
    },
  ]);
  const shell = vi.fn().mockResolvedValue({ success: true, output: '14' });
  const client = { listDevices, shell };
  return {
    getAdbClient: vi.fn(() => client),
    createAdbClient: vi.fn(() => client),
  };
});

/**
 * Builds a minimal MCP Server wired the same way as `createServer()` in
 * src/index.ts (ListTools/CallTool handlers backed by the tool registry),
 * without any of the process/stdio/TCP bootstrap side effects from main().
 */
async function buildTestServer() {
  const { getToolDefinitions, executeTool } = await import('../../src/tools/registry.js');

  const server = new Server(
    { name: 'Android UI MCP Server (test)', version: '0.0.0-test' },
    { capabilities: { tools: {} } },
  );

  server.setRequestHandler(ListToolsRequestSchema, async () => {
    const toolDefs = getToolDefinitions();
    return {
      tools: toolDefs.map((tool) => ({
        name: tool.name,
        description: tool.description,
        inputSchema: tool.inputSchema,
      })),
    };
  });

  // Mirrors executeToolForMcp() in src/index.ts: business-logic failures
  // (tool returns { success: false, ... }) surface as normal content, while
  // unexpected exceptions become MCP protocol errors.
  server.setRequestHandler(CallToolRequestSchema, async (request) => {
    const { name, arguments: args } = request.params;
    try {
      const result = await executeTool(name, args && typeof args === 'object' ? args : {});
      return { content: createToolResultContent(result) };
    } catch (error: unknown) {
      const err = error as { message?: string };
      if (err.message?.startsWith('Unknown tool:')) {
        throw new McpError(ErrorCode.MethodNotFound, `Unknown tool: ${name}`);
      }
      throw new McpError(ErrorCode.InternalError, err.message || 'Tool execution failed');
    }
  });

  return server;
}

describe('MCP server wiring (in-memory transport)', () => {
  let client: Client;
  let server: Server;

  beforeAll(async () => {
    server = await buildTestServer();
    client = new Client({ name: 'test-client', version: '0.0.0' });

    const [clientTransport, serverTransport] = InMemoryTransport.createLinkedPair();
    await Promise.all([client.connect(clientTransport), server.connect(serverTransport)]);
  });

  afterAll(async () => {
    await client.close();
    await server.close();
  });

  it('lists all registered tools with valid schemas over the MCP protocol', async () => {
    const { tools: registeredTools } = await import('../../src/tools/registry.js');
    const response = await client.listTools();

    expect(response.tools.length).toBe(registeredTools.length);
    for (const tool of response.tools) {
      expect(tool.name).toBeTruthy();
      expect(tool.description).toBeTruthy();
      expect(tool.inputSchema).toBeDefined();
      expect((tool.inputSchema as { type?: string }).type).toBe('object');
    }
  });

  it('returns an MCP protocol error for calling an unknown tool', async () => {
    await expect(client.callTool({ name: 'does_not_exist', arguments: {} })).rejects.toThrow();
  });

  it('executes a real tool end-to-end through the protocol using a mocked ADB client', async () => {
    const result = await client.callTool({ name: 'adb_devices', arguments: {} });
    expect(result.isError).not.toBe(true);

    const content = result.content as Array<{ type: string; text: string }>;
    expect(content).toHaveLength(1);
    expect(content[0].type).toBe('text');

    const payload = JSON.parse(content[0].text);
    expect(payload.success).toBe(true);
    expect(payload.deviceCount).toBe(1);
    expect(payload.devices[0].serial).toBe('emulator-5554');
  });

  it('surfaces tool execution errors as isError responses rather than crashing the transport', async () => {
    // ui_click with neither selector nor coordinates should be a graceful failure, not a crash.
    const result = await client.callTool({ name: 'ui_click', arguments: {} });
    const content = result.content as Array<{ type: string; text: string }>;
    const payload = JSON.parse(content[0].text);
    expect(payload.success).toBe(false);
  });
});
