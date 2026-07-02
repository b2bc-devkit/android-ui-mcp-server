#!/usr/bin/env node
/**
 * "Real" MCP test agent.
 *
 * Connects to the Android UI MCP Server as a genuine
 * @modelcontextprotocol/sdk `Client` - not by importing tool implementations
 * directly like tests/e2e/realDevice.test.ts does - so every tool call goes
 * through the exact same code path a real AI agent (Claude Desktop, Cursor,
 * etc.) would use, and therefore shows up live in the server's admin UI
 * ("Agenci" / "Narzędzia" panels) under a distinct agent identity.
 *
 * It attaches over the MCP TCP JSON-RPC bridge (MCP_PORT, default 7333)
 * rather than stdio, because stdio only works between a process and a child
 * it directly spawned - it cannot attach "from outside" to a server that is
 * already running (e.g. the one whose dashboard you already have open in a
 * browser tab). If nothing answers on that port yet, this script starts the
 * server itself (building it first if needed) before connecting.
 *
 * By default it attempts EVERY registered tool with best-effort synthesized
 * arguments (see synthesizeArgs below) - most read-only/query tools should
 * genuinely succeed, while tools that need very specific app context (an
 * open WebView, a matching UI element, ...) are expected to fail cleanly;
 * the point is that they were really invoked through the real protocol, not
 * that every single one succeeds.
 *
 * Package-lifecycle tools (adb_install / adb_clearAppData / adb_uninstall,
 * and anything else that needs a "packageName") are run for real too, but
 * always against a throwaway, dedicated test APK built on the fly by
 * scripts/ensureTestApk.mjs (package "com.mcp.testagent.dummy") - never
 * against a real, user-installed app. adb_install runs first (installing
 * it), everything else uses its package name, and adb_clearAppData /
 * adb_uninstall run last (tearing it back down again).
 *
 * adb_wifi_disconnect is genuinely run too (nothing to sandbox it against),
 * but always dead last, since it may drop the ADB-over-WiFi link the rest
 * of the sweep depends on.
 *
 * Usage:
 *   node scripts/testAgent.mjs <emulator|device> <serial>
 * (also reads MCP_TEST_TARGET / MCP_TEST_SERIAL / ANDROID_SERIAL / MCP_PORT
 * as fallbacks, matching scripts/run-tests-on-target.mjs)
 */

import { existsSync } from 'node:fs';
import { spawn, spawnSync } from 'node:child_process';
import path from 'node:path';
import os from 'node:os';
import { fileURLToPath } from 'node:url';
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { TcpLineTransport, probeMcpTcpBridge } from './mcpTcpTransport.mjs';
import { ensureTestApk } from './ensureTestApk.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, '..');

const TARGET = process.argv[2] || process.env.MCP_TEST_TARGET || 'device';
const SERIAL = process.argv[3] || process.env.MCP_TEST_SERIAL || process.env.ANDROID_SERIAL || '';
const MCP_PORT = Number(process.env.MCP_PORT) || 7333;
const PER_TOOL_TIMEOUT_MS = Number(process.env.MCP_TEST_AGENT_TOOL_TIMEOUT_MS) || 20000;

// Run before everything else that might need a packageName.
const APK_INSTALL_TOOL = 'adb_install';
// Run last, in this order, to tear the test app back down again.
const APK_TEARDOWN_TOOLS = ['adb_clearAppData', 'adb_uninstall'];
// Run dead last of all: may drop the ADB-over-WiFi link the sweep runs over.
const CONNECTIVITY_RISK_TOOLS = ['adb_wifi_disconnect'];

function orderTools(tools) {
  const byName = new Map(tools.map((t) => [t.name, t]));
  const head = [APK_INSTALL_TOOL].map((n) => byName.get(n)).filter(Boolean);
  const tail = APK_TEARDOWN_TOOLS.map((n) => byName.get(n)).filter(Boolean);
  const veryLast = CONNECTIVITY_RISK_TOOLS.map((n) => byName.get(n)).filter(Boolean);
  const excluded = new Set([APK_INSTALL_TOOL, ...APK_TEARDOWN_TOOLS, ...CONNECTIVITY_RISK_TOOLS]);
  const middle = tools.filter((t) => !excluded.has(t.name));
  return [...head, ...middle, ...tail, ...veryLast];
}

function isWindows() {
  return process.platform === 'win32';
}

function log(message) {
  console.log(`[test-agent] ${message}`);
}

async function ensureServerRunning() {
  if (await probeMcpTcpBridge({ port: MCP_PORT })) {
    log(`MCP server already running (TCP bridge on 127.0.0.1:${MCP_PORT}).`);
    return { alreadyRunning: true };
  }

  log(`No MCP server detected on 127.0.0.1:${MCP_PORT}; starting it...`);

  const distEntry = path.join(PROJECT_ROOT, 'dist', 'index.js');
  if (!existsSync(distEntry)) {
    log('dist/index.js not found; running "npm run build" first...');
    const buildResult = spawnSync('npm', ['run', 'build'], {
      cwd: PROJECT_ROOT,
      stdio: 'inherit',
      shell: isWindows(),
      windowsHide: true
    });
    if (buildResult.status !== 0) {
      throw new Error('npm run build failed; cannot start the MCP server.');
    }
  }

  const child = spawn(process.execPath, [distEntry], {
    cwd: PROJECT_ROOT,
    detached: !isWindows(),
    stdio: 'ignore',
    windowsHide: true,
    env: { ...process.env, MCP_PORT: String(MCP_PORT) }
  });
  child.unref();

  const timeoutMs = 60000;
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    if (await probeMcpTcpBridge({ port: MCP_PORT, timeoutMs: 1000 })) {
      log(`MCP server started (pid ${child.pid}); TCP bridge ready on 127.0.0.1:${MCP_PORT}.`);
      return { alreadyRunning: false, pid: child.pid };
    }
    await new Promise((resolve) => setTimeout(resolve, 750));
  }
  throw new Error(`MCP server did not become reachable on 127.0.0.1:${MCP_PORT} within ${timeoutMs}ms.`);
}

// ---------------------------------------------------------------------------
// Best-effort argument synthesis from each tool's JSON schema.
// ---------------------------------------------------------------------------

function nonExistentPath(hint) {
  return path.join(os.tmpdir(), `mcp-test-agent-${hint}-${Date.now()}.does-not-exist`);
}

function pickSafeEnumValue(enumValues) {
  const preferred = enumValues.find((v) => ['list', 'status', 'get'].includes(v));
  return preferred ?? enumValues[0];
}

function synthesizeString(toolName, propName, schema, ctx) {
  const n = propName.toLowerCase();

  if (Array.isArray(schema.enum) && schema.enum.length > 0) {
    return pickSafeEnumValue(schema.enum);
  }

  if (n === 'serial') return ctx.serial;
  // Prefer our own disposable test app (see ensureTestApk.mjs) over the real
  // foreground app for anything package-scoped, so mutating tools never
  // touch a real, user-installed app.
  if (n === 'packagename' || n === 'apppackage') return ctx.testPackageName || ctx.packageName || 'com.android.settings';
  if (n === 'activity' || n === 'activityname') return ctx.activityName || '.MainActivity';
  if (n === 'component' || n === 'componentname') return ctx.componentName || `${ctx.testPackageName || ctx.packageName || 'com.android.settings'}/.MainActivity`;
  if (n === 'selector') return toolName.startsWith('pw_') ? 'body' : '//node';
  if (n === 'key') return toolName.startsWith('pw_') ? 'Enter' : 'back';
  if (n === 'action') return 'com.mcp.testAgent.PING';
  if (n === 'permission') return 'android.permission.INTERNET';
  if (n === 'mode') return 'grant';
  if (n === 'command') return 'echo mcp-test-agent';
  if (n.endsWith('path')) return nonExistentPath(n);
  if (n === 'text' || n === 'value') return 'MCP Test Agent';
  if (n === 'ip' || n === 'host' || n === 'address') return '127.0.0.1:1';
  if (n === 'url') return 'about:blank';
  if (n === 'expression' || n === 'script' || n === 'code') return '1 + 1';
  if (n === 'query') return 'MCP Test Agent';
  if (n === 'stopcondition') return 'true';
  return '';
}

function synthesizeNumber(propName, ctx) {
  const n = propName.toLowerCase();
  if (['x', 'fromx', 'startx', 'tox', 'endx'].includes(n)) return Math.floor((ctx.screenWidth || 1080) / 2);
  if (['y', 'fromy', 'starty'].includes(n)) return Math.floor((ctx.screenHeight || 1920) * 0.7);
  if (['toy', 'endy'].includes(n)) return Math.floor((ctx.screenHeight || 1920) * 0.3);
  if (n.includes('timeout')) return 3000;
  if (n.includes('duration') || n === 'intervalms') return 300;
  if (n === 'quality') return 80;
  if (n === 'scale' || n === 'speed') return 1;
  if (n === 'maxiterations') return 1;
  return 0;
}

function synthesizeValue(toolName, propName, schema, ctx) {
  if (!schema || typeof schema !== 'object') return undefined;
  switch (schema.type) {
    case 'string': return synthesizeString(toolName, propName, schema, ctx);
    case 'number':
    case 'integer': return synthesizeNumber(propName, ctx);
    case 'boolean': return typeof schema.default === 'boolean' ? schema.default : false;
    case 'array': return [];
    case 'object': return {};
    default: return undefined;
  }
}

// Overrides for tools whose most useful/realistic invocation isn't just
// "fill in the required fields" - e.g. tap/swipe tools need coordinates to
// actually do anything even though the schema doesn't require them.
function buildSpecialArgs(toolName, ctx) {
  const centerX = Math.floor((ctx.screenWidth || 1080) / 2);
  const upperY = Math.floor((ctx.screenHeight || 1920) * 0.7);
  const lowerY = Math.floor((ctx.screenHeight || 1920) * 0.3);

  switch (toolName) {
    case 'ui_click':
      return { x: centerX, y: upperY };
    case 'ui_swipe':
      return { fromX: centerX, fromY: upperY, toX: centerX, toY: lowerY };
    case 'ui_scrollTo':
      return { selector: '//node', direction: 'down' };
    case 'adb_wifi_connect':
      return { address: '127.0.0.1:1' };
    case 'adb_startActivity':
      // Re-launches whatever app is already in the foreground - harmless.
      return ctx.packageName ? { packageName: ctx.packageName, activity: ctx.activityName } : {};
    case 'adb_install':
      // Install our own disposable test app (see ensureTestApk.mjs), never a
      // real APK path - this is the only "apkPath" we ever pass for real.
      return ctx.testApkPath ? { apkPath: ctx.testApkPath } : null;
    default:
      return null;
  }
}

function synthesizeArgs(tool, ctx) {
  const special = buildSpecialArgs(tool.name, ctx);
  const properties = tool.inputSchema?.properties || {};
  const required = new Set(tool.inputSchema?.required || []);

  const args = { ...(special || {}) };

  if (properties.serial && args.serial === undefined) {
    args.serial = ctx.serial;
  }

  for (const [propName, schema] of Object.entries(properties)) {
    if (args[propName] !== undefined) continue;
    if (!required.has(propName)) continue;
    const value = synthesizeValue(tool.name, propName, schema, ctx);
    if (value !== undefined) args[propName] = value;
  }

  return args;
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------

function withTimeout(promise, ms, label) {
  let timer;
  const timeout = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error(`${label} timed out after ${ms}ms`)), ms);
  });
  return Promise.race([promise, timeout]).finally(() => clearTimeout(timer));
}

async function main() {
  if (!SERIAL) {
    log('No target serial (MCP_TEST_SERIAL/ANDROID_SERIAL not set); nothing to test against, skipping.');
    return;
  }

  await ensureServerRunning();

  const agentId = `test-agent:${TARGET}:${SERIAL}`;
  const agentName = `Test Agent (${TARGET === 'emulator' ? 'Emulator' : 'Urządzenie'} ${SERIAL})`;

  const client = new Client({ name: 'mcp-test-agent', version: '1.0.0' }, { capabilities: {} });
  const transport = new TcpLineTransport({ port: MCP_PORT });

  log(`Connecting to MCP server as "${agentName}" (${agentId})...`);
  await client.connect(transport);
  log('Connected. Fetching tool catalog...');

  const { tools } = await client.listTools();
  log(`Discovered ${tools.length} tools. Warming up device context...`);

  const ctx = { serial: SERIAL };

  const callTool = async (name, args) => client.callTool({ name, arguments: args, _meta: { agentId, agentName } });

  // Best-effort warm-up so heuristics below (packageName/activity/screen
  // size) reflect the real device instead of hardcoded guesses.
  try {
    const info = await withTimeout(callTool('ui_getDeviceInfo', { serial: SERIAL }), PER_TOOL_TIMEOUT_MS, 'ui_getDeviceInfo warm-up');
    const parsed = extractJson(info);
    if (parsed?.device?.screen) {
      ctx.screenWidth = parsed.device.screen.width;
      ctx.screenHeight = parsed.device.screen.height;
    }
  } catch (error) {
    log(`Warm-up ui_getDeviceInfo failed (non-fatal): ${error.message || error}`);
  }

  try {
    const activity = await withTimeout(callTool('ui_getCurrentActivity', { serial: SERIAL }), PER_TOOL_TIMEOUT_MS, 'ui_getCurrentActivity warm-up');
    const parsed = extractJson(activity);
    if (parsed?.success) {
      ctx.packageName = parsed.packageName;
      ctx.activityName = parsed.activityName;
      ctx.componentName = parsed.componentName;
    }
  } catch (error) {
    log(`Warm-up ui_getCurrentActivity failed (non-fatal): ${error.message || error}`);
  }

  // Build (or reuse a cached) disposable test APK so package-lifecycle
  // tools (install/uninstall/clearAppData/permissions/...) can be run for
  // real without ever touching a real, user-installed app.
  let apkAvailable = false;
  try {
    const { apkPath, packageName } = await ensureTestApk();
    ctx.testApkPath = apkPath;
    ctx.testPackageName = packageName;
    apkAvailable = true;
    log(`Test APK ready: ${packageName} (${apkPath})`);
  } catch (error) {
    log(`Could not build the disposable test APK (non-fatal, skipping apk-lifecycle tools): ${error.message || error}`);
  }

  log(`Context: package=${ctx.packageName || 'unknown'} testPackage=${ctx.testPackageName || 'unavailable'} screen=${ctx.screenWidth || '?'}x${ctx.screenHeight || '?'}`);

  const results = { attempted: 0, succeeded: 0, failed: 0, skipped: 0 };
  const orderedTools = orderTools(tools);
  const apkLifecycleTools = new Set([APK_INSTALL_TOOL, ...APK_TEARDOWN_TOOLS]);

  for (const tool of orderedTools) {
    if (!apkAvailable && apkLifecycleTools.has(tool.name)) {
      log(`SKIP  ${tool.name} (no disposable test APK available)`);
      results.skipped += 1;
      continue;
    }

    const args = synthesizeArgs(tool, ctx);
    results.attempted += 1;

    try {
      const result = await withTimeout(callTool(tool.name, args), PER_TOOL_TIMEOUT_MS, tool.name);
      const parsed = extractJson(result);
      const success = parsed?.success !== false;
      if (success) {
        results.succeeded += 1;
        log(`OK    ${tool.name}`);
      } else {
        results.failed += 1;
        log(`FAIL  ${tool.name}: ${parsed?.error || 'tool reported failure'}`);
      }
    } catch (error) {
      results.failed += 1;
      log(`ERROR ${tool.name}: ${error.message || error}`);
    }
  }

  log(`Done. attempted=${results.attempted} succeeded=${results.succeeded} failed=${results.failed} skipped=${results.skipped}`);
  log('(Failures above are expected for tools needing specific app/UI context - e.g. a matching WebView or UI element - the goal is that every tool was really invoked through the live MCP protocol, visible in the admin UI, not that all of them succeed.)');

  await client.close();
}

function extractJson(callToolResult) {
  const text = callToolResult?.content?.find((entry) => entry.type === 'text')?.text;
  if (!text) return undefined;
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

main().catch((error) => {
  console.error(`[test-agent] Fatal error: ${error.message || error}`);
  process.exitCode = 1;
});
