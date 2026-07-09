import { describe, expect, it, vi } from 'vitest';

/**
 * Generic smoke test for every registered MCP tool.
 *
 * Goal: prove that none of the ~70 tools can crash the MCP server process
 * (unhandled rejection/throw) or hang, regardless of what arguments an
 * agent sends - without requiring a real Android device, WebView, or
 * network access. Correctness of each tool's business logic is covered by
 * the more targeted tests under tests/tools/**.
 *
 * Strategy: replace every external I/O boundary (ADB, UIAutomator2 bridge,
 * Chrome DevTools/WebView bridge, Playwright WebView controller) with a
 * lenient stub that never throws and always resolves. Most tool executors
 * in this codebase wrap their logic in try/catch and return
 * `{ success: false, error }` on failure; a few instead throw a plain Error
 * on invalid input/failure, which is also an acceptable outcome because the
 * MCP transport layer (see src/index.ts's executeToolForMcp) converts any
 * thrown Error into a proper JSON-RPC error response rather than crashing
 * the process. What must never happen is: a hang, or a rejection with
 * something that isn't a well-formed Error (which could break that
 * conversion).
 */

// A safe fallback for any method we haven't explicitly modeled: resolves to
// an empty array, which supports common array operations and destructuring
// without throwing, while also being a real Promise so `.catch()` works.
function createStub(explicit: Record<string, (...args: unknown[]) => unknown>): unknown {
  return new Proxy(
    {},
    {
      get(_target, prop) {
        if (typeof prop !== 'string') return undefined;
        if (prop in explicit) return explicit[prop];
        return (..._args: unknown[]) => Promise.resolve([]);
      },
    },
  );
}

const adbStub = createStub({
  listDevices: () => Promise.resolve([]),
  shell: () => Promise.resolve({ success: true, output: '' }),
  screenshot: () => Promise.resolve({ success: false, error: 'mocked: no device' }),
  screenshotElement: () => Promise.resolve({ success: false, error: 'mocked: no device' }),
  pull: () => Promise.resolve({ success: true }),
  push: () => Promise.resolve({ success: true }),
  getScreenSize: () => Promise.resolve({ width: 1080, height: 1920 }),
  getLogicalScreenSize: () => Promise.resolve({ width: 1080, height: 1920, isOverride: false }),
  dumpUiHierarchy: () => Promise.resolve({ success: true, path: '/tmp/mock_dump.xml' }),
  keyEvent: () => Promise.resolve({ success: true }),
  launchApp: () => Promise.resolve({ success: true }),
  setDevice: () => undefined,
});

const uiAutomatorBridgeStub = createStub({
  getUiTree: () => Promise.resolve({ rotation: 0, nodes: [] }),
  getUiXml: () => Promise.resolve('<hierarchy rotation="0"></hierarchy>'),
  clearCache: () => undefined,
  click: () => Promise.resolve({ success: true, x: 0, y: 0 }),
  clickAt: () => Promise.resolve({ success: true, x: 0, y: 0 }),
  swipe: () => Promise.resolve({ success: true }),
  swipeOnElement: () => Promise.resolve({ success: true }),
  inputText: () => Promise.resolve({ success: true }),
  inputTextDirect: () => Promise.resolve({ success: true }),
  launchApp: () => Promise.resolve({ success: true }),
  findByXPath: () => Promise.resolve([]),
  waitForElement: () => Promise.resolve(null),
  getScreenSize: () => Promise.resolve({ width: 1080, height: 1920 }),
});

const chromeDevToolsBridgeStub = createStub({
  isConnected: () => false,
  getConnectedPackageName: () => undefined,
  getLastConnectError: () => undefined,
  getConsoleLogs: () => [],
  clearConsoleLogs: () => undefined,
  listWebViews: () => Promise.resolve([]),
  connect: () => Promise.resolve(false),
  disconnect: () => Promise.resolve(undefined),
  detectCspBlocking: () => Promise.resolve({ blocked: false }),
  getPageInfo: () => Promise.resolve({ url: '', title: '', cspBlocking: false }),
});

const playwrightControllerStub = { request: () => Promise.resolve({ success: true }) };

vi.mock('../../src/adb/adbClient.js', () => ({
  getAdbClient: vi.fn(() => adbStub),
  createAdbClient: vi.fn(() => adbStub),
}));

vi.mock('../../src/ui/uiAutomatorBridge.js', () => ({
  getUiAutomatorBridge: vi.fn(() => uiAutomatorBridgeStub),
}));

vi.mock('../../src/webview/chromeDevTools.js', () => ({
  getChromeDevToolsBridge: vi.fn(() => chromeDevToolsBridgeStub),
  createChromeDevToolsBridge: vi.fn(() => chromeDevToolsBridgeStub),
}));

vi.mock('../../src/playwright/controller.js', () => ({
  PlaywrightController: { getInstance: vi.fn(() => playwrightControllerStub) },
  isPlaywrightBootstrapError: vi.fn(() => false),
}));

interface JsonSchemaProperty {
  type?: string;
  enum?: unknown[];
  properties?: Record<string, JsonSchemaProperty>;
}

/** Generates a plausible dummy value for a JSON-schema-ish property definition. */
function sampleValueFor(propSchema: JsonSchemaProperty): unknown {
  if (propSchema.enum && propSchema.enum.length > 0) {
    return propSchema.enum[0];
  }
  switch (propSchema.type) {
    case 'string':
      return 'test-value';
    case 'number':
    case 'integer':
      return 1;
    case 'boolean':
      return true;
    case 'array':
      return [];
    case 'object': {
      if (!propSchema.properties) return {};
      return buildDummyArgs(propSchema.properties);
    }
    default:
      return 'test-value';
  }
}

function buildDummyArgs(properties: Record<string, JsonSchemaProperty>): Record<string, unknown> {
  const args: Record<string, unknown> = {};
  for (const [key, propSchema] of Object.entries(properties)) {
    args[key] = sampleValueFor(propSchema);
  }
  return args;
}

/**
 * Invokes a tool and asserts the MCP-server-level reliability contract:
 * the call must settle (not hang), and however it settles must be safe for
 * the transport layer to turn into a response - either a plain object
 * result, or a rejection with a well-formed Error.
 */
async function assertToolCallIsSafe(
  tool: {
    definition: { name: string };
    execute: (args: Record<string, unknown>) => Promise<object>;
  },
  args: Record<string, unknown>,
): Promise<void> {
  let result: unknown;
  let thrown: unknown;
  try {
    result = await tool.execute(args);
  } catch (error) {
    thrown = error;
  }

  if (thrown !== undefined) {
    expect(
      thrown,
      `tool "${tool.definition.name}" rejected with a non-Error value: ${String(thrown)}`,
    ).toBeInstanceOf(Error);
    return;
  }

  expect(typeof result, `tool "${tool.definition.name}" did not resolve to an object`).toBe(
    'object',
  );
  expect(result, `tool "${tool.definition.name}" resolved to null`).not.toBeNull();
}

describe('all registered MCP tools (smoke test with mocked I/O)', () => {
  it('every tool settles safely (resolves to an object or throws a real Error) with empty args', async () => {
    const { tools } = await import('../../src/tools/registry.js');
    expect(tools.length).toBeGreaterThan(0);

    for (const tool of tools) {
      // biome-ignore lint/performance/noAwaitInLoops: sequential test execution for isolation
      await assertToolCallIsSafe(tool, {});
    }
  }, 60000);

  it('every tool settles safely (resolves to an object or throws a real Error) with schema-derived dummy args', async () => {
    const { tools } = await import('../../src/tools/registry.js');

    for (const tool of tools) {
      const dummyArgs = buildDummyArgs(
        tool.definition.inputSchema.properties as Record<string, JsonSchemaProperty>,
      );
      // biome-ignore lint/performance/noAwaitInLoops: sequential test execution for isolation
      await assertToolCallIsSafe(tool, dummyArgs);
    }
  }, 60000);
});
