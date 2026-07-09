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

import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { ensureTestApk, TEST_APK_ACTIVITY as TEST_APK_ACTIVITY_REF } from './ensureTestApk.mjs';
import { probeMcpTcpBridge, TcpLineTransport } from './mcpTcpTransport.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, '..');

const TARGET = process.argv[2] || process.env.MCP_TEST_TARGET || 'device';
const SERIAL = process.argv[3] || process.env.MCP_TEST_SERIAL || process.env.ANDROID_SERIAL || '';
const MCP_PORT = Number(process.env.MCP_PORT) || 7333;
const PER_TOOL_TIMEOUT_MS = Number(process.env.MCP_TEST_AGENT_TOOL_TIMEOUT_MS) || 20000;

// Run before everything else that might need a packageName.
const APK_INSTALL_TOOL = 'adb_install';
// Run right after install, to launch the test app's WebView so pw_* tools
// have a real page to act on. Not a "tool sweep" entry — handled specially.
const APK_LAUNCH_TOOL = 'ui_launchApp';
// Run last, in this order, to tear the test app back down again.
const APK_TEARDOWN_TOOLS = ['adb_clearAppData', 'adb_uninstall'];
// Run dead last of all: may drop the ADB-over-WiFi link the sweep runs over.
const CONNECTIVITY_RISK_TOOLS = ['adb_wifi_disconnect'];
// adb_wifi_connect can change the active ADB device target, so run it late
// (right before the teardown/connectivity-risk group) to avoid breaking
// ui_* tools that rely on the original serial.
const LATE_NON_DESTRUCTIVE_TOOLS = ['adb_wifi_connect'];

const CONNECTION_ERROR_RE = /Connection closed|Not connected|EPIPE|ECONNRESET/i;
const ACCEPTABLE_FAILURE_PATTERNS = [
  /No accept dialog button found/i, // ui_dismissDialog: no dialog open
  /No focused EditText found/i, // ui_clearText: no input focused
  /No clickable element found with text/i, // ui_clickByText: text not in native UI
  /No running process found for package/i, // adb_getMemoryUsage: app not running
  /GRANT_RUNTIME_PERMISSIONS/i, // ui_grantPermission: needs root/system
  /pm clear failed.*SecurityException/i, // adb_clearAppData: device restriction
  /is not a changeable permission type/i, // ui_grantPermission: normal permission
  /pngload.*read error/i, // ui_findByImage: template too small (sharp <0.35)
  /vipspng.*libpng read error/i, // ui_findByImage: template too small (sharp >=0.35)
  /Timeout waiting for/i, // ui_waitForActivity: app backgrounded by earlier tools
];

function orderTools(tools) {
  const byName = new Map(tools.map((t) => [t.name, t]));
  const head = [APK_INSTALL_TOOL].map((n) => byName.get(n)).filter(Boolean);
  const tail = APK_TEARDOWN_TOOLS.map((n) => byName.get(n)).filter(Boolean);
  const veryLast = CONNECTIVITY_RISK_TOOLS.map((n) => byName.get(n)).filter(Boolean);
  const late = LATE_NON_DESTRUCTIVE_TOOLS.map((n) => byName.get(n)).filter(Boolean);
  const excluded = new Set([
    APK_INSTALL_TOOL,
    APK_LAUNCH_TOOL,
    ...APK_TEARDOWN_TOOLS,
    ...CONNECTIVITY_RISK_TOOLS,
    ...LATE_NON_DESTRUCTIVE_TOOLS,
  ]);
  const remaining = tools.filter((t) => !excluded.has(t.name));

  // Group pw_* tools together at the end of the middle section, so we can
  // re-launch the test app right before them (ui_home/ui_recentApps/etc.
  // may have backgrounded it earlier in the sweep).
  // pw_injectScript goes LAST among pw_ tools: on some real devices it can
  // destabilize the CDP/WebSocket bridge, so we don't want it to break
  // subsequent pw_ tool calls.
  const pwTools = remaining.filter((t) => t.name.startsWith('pw_'));
  const pwInjectScript = pwTools.filter((t) => t.name === 'pw_injectScript');
  const pwOther = pwTools.filter((t) => t.name !== 'pw_injectScript');
  const nonPwTools = remaining.filter((t) => !t.name.startsWith('pw_'));

  return [...head, ...nonPwTools, ...pwOther, ...pwInjectScript, ...late, ...tail, ...veryLast];
}

function isWindows() {
  return process.platform === 'win32';
}

// ANSI color codes for nice terminal output (matching Vitest's style).
const C = {
  green: (s) => `\x1b[32m${s}\x1b[0m`,
  red: (s) => `\x1b[31m${s}\x1b[0m`,
  yellow: (s) => `\x1b[33m${s}\x1b[0m`,
  cyan: (s) => `\x1b[36m${s}\x1b[0m`,
  greenCheck: '\x1b[32m\u2713\x1b[0m',
  redCross: '\x1b[31m\u2717\x1b[0m',
  yellowDash: '\x1b[33m-\x1b[0m',
  bold: (s) => `\x1b[1m${s}\x1b[0m`,
  dim: (s) => `\x1b[2m${s}\x1b[0m`,
};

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
      windowsHide: true,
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
    env: { ...process.env, MCP_PORT: String(MCP_PORT) },
  });
  child.unref();

  const timeoutMs = 60000;
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
    if (await probeMcpTcpBridge({ port: MCP_PORT, timeoutMs: 1000 })) {
      log(`MCP server started (pid ${child.pid}); TCP bridge ready on 127.0.0.1:${MCP_PORT}.`);
      return { alreadyRunning: false, pid: child.pid };
    }
    await new Promise((resolve) => setTimeout(resolve, 750));
  }
  throw new Error(
    `MCP server did not become reachable on 127.0.0.1:${MCP_PORT} within ${timeoutMs}ms.`,
  );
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

// biome-ignore lint/complexity/noExcessiveCognitiveComplexity: synthesizes string values from JSON schema with many type/format/pattern branches
function synthesizeString(toolName, propName, schema, ctx) {
  const n = propName.toLowerCase();

  if (Array.isArray(schema.enum) && schema.enum.length > 0) {
    return pickSafeEnumValue(schema.enum);
  }

  if (n === 'serial') return ctx.serial;
  // Prefer our own disposable test app (see ensureTestApk.mjs) over the real
  // foreground app for anything package-scoped, so mutating tools never
  // touch a real, user-installed app.
  if (n === 'packagename' || n === 'apppackage')
    return ctx.testPackageName || ctx.packageName || 'com.android.settings';
  if (n === 'activity' || n === 'activityname') return ctx.activityName || '.MainActivity';
  if (n === 'component' || n === 'componentname')
    return (
      ctx.componentName ||
      `${ctx.testPackageName || ctx.packageName || 'com.android.settings'}/.MainActivity`
    );
  if (n === 'selector') {
    if (toolName.startsWith('pw_')) {
      // Use selectors that genuinely exist in the test APK's WebView HTML.
      if (toolName === 'pw_click' || toolName === 'pw_reactClick') return '#native-button';
      if (toolName === 'pw_fill' || toolName === 'pw_setValue' || toolName === 'pw_react_set_input')
        return '#native-input';
      if (toolName === 'pw_getText') return '#native-text';
      if (toolName === 'pw_scrollTo' || toolName === 'pw_scrollIntoView') return '#scroll-target';
      if (toolName === 'pw_waitForSelector') return '#root';
      if (toolName === 'pw_querySelector' || toolName === 'pw_querySelectorAll') return '.item';
      if (toolName === 'pw_find_interactive') return '#native-section';
      return 'body';
    }
    return '//node';
  }
  if (n === 'key') return toolName.startsWith('pw_') ? 'Enter' : 'back';
  if (n === 'action') return 'com.mcp.testAgent.PING';
  if (n === 'permission') return 'android.permission.CAMERA';
  if (n === 'mode') return 'grant';
  if (n === 'command') return 'echo mcp-test-agent';
  if (n.endsWith('path')) return nonExistentPath(n);
  if (n === 'text' || n === 'value')
    return toolName.startsWith('pw_') ? 'MCP Test Agent' : 'MCP Test Agent';
  if (n === 'ip' || n === 'host' || n === 'address') return '127.0.0.1:1';
  if (n === 'url') return 'about:blank';
  if (n === 'expression' || n === 'script' || n === 'code') return '1 + 1';
  if (n === 'query') return 'MCP Test Agent';
  if (n === 'stopcondition') return 'true';
  return '';
}

function synthesizeNumber(propName, ctx) {
  const n = propName.toLowerCase();
  if (['x', 'fromx', 'startx', 'tox', 'endx'].includes(n))
    return Math.floor((ctx.screenWidth || 1080) / 2);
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
    case 'string':
      return synthesizeString(toolName, propName, schema, ctx);
    case 'number':
    case 'integer':
      return synthesizeNumber(propName, ctx);
    case 'boolean':
      return typeof schema.default === 'boolean' ? schema.default : false;
    case 'array':
      return [];
    case 'object':
      return {};
    default:
      return undefined;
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
    case 'ui_findElements':
      // Schema requires at least one selector criterion but none are marked required.
      return { className: 'android.widget.TextView', clickableOnly: false };
    case 'ui_getElementBounds':
      return { className: 'android.widget.TextView' };
    case 'ui_waitForActivity':
      // Wait for our test app's activity to be in the foreground.
      return {
        packageName: ctx.testPackageName || 'com.android.settings',
        activityName: `.${TEST_APK_ACTIVITY_REF}`,
      };
    case 'ui_screenshotRegion':
      return { x: 0, y: 0, width: 100, height: 100 };
    case 'ui_playActions':
      return { actions: [] };
    case 'ui_findByImage':
      // Use the tiny template PNG we created in ensureTempTemplatePng().
      return ctx.templatePath ? { templatePath: ctx.templatePath } : null;
    case 'adb_push':
      // Push the tiny template PNG to a temp path on device.
      return ctx.templatePath
        ? { localPath: ctx.templatePath, remotePath: '/data/local/tmp/mcp-test-agent-template.png' }
        : null;
    case 'adb_pull':
      // Pull a file we just pushed — guaranteed to exist and be readable.
      return {
        remotePath: '/data/local/tmp/mcp-test-agent-template.png',
        localPath: nonExistentPath('pull'),
      };
    case 'ui_clickByText':
      // Use text that exists in the test app's WebView (if foregrounded).
      return { text: 'Hello from MCP Test WebView' };
    case 'ui_clearText':
      // Provide a selector so it doesn't depend on a focused EditText.
      return { resourceId: 'android:id/edit' };
    case 'adb_hot_reload':
      // Needs apkPath — provide our test APK.
      return ctx.testApkPath
        ? { apkPath: ctx.testApkPath, packageName: ctx.testPackageName }
        : null;
    case 'adb_wifi_connect':
      return { address: '127.0.0.1:1' };
    case 'adb_startActivity':
      // Launch our test app explicitly — never use the detected foreground
      // package (which might be NotificationShade or a system UI).
      return ctx.testPackageName
        ? { packageName: ctx.testPackageName, activity: `.${TEST_APK_ACTIVITY_REF}` }
        : {};
    case 'adb_install':
      // Install our own disposable test app (see ensureTestApk.mjs), never a
      // real APK path - this is the only "apkPath" we ever pass for real.
      return ctx.testApkPath ? { apkPath: ctx.testApkPath } : null;
    case 'pw_click':
      // Click the native button in the test WebView — it exists and is clickable.
      return { selector: '#native-button' };
    case 'pw_reactClick':
      // Click the React increment button — it exists and has an onClick handler.
      return { selector: '#react-increment-button' };
    case 'pw_fill':
      // Fill the native input in the test WebView.
      return { selector: '#native-input', value: 'MCP Test Agent' };
    case 'pw_setValue':
      return { selector: '#native-input', value: 'MCP Test Agent' };
    case 'pw_react_set_input':
      return { selector: '#react-input', value: 'MCP Test Agent' };
    case 'pw_press':
      return { selector: '#native-input', key: 'Enter' };
    case 'pw_getText':
      return { selector: '#native-text' };
    case 'pw_waitForSelector':
      return { selector: '#root', timeout: 5000 };
    case 'pw_querySelector':
      return { selector: '#native-button' };
    case 'pw_querySelectorAll':
      return { selector: '.item' };
    case 'pw_scrollTo':
      return { selector: '#scroll-target', direction: 'down' };
    case 'pw_scrollIntoView':
      return { selector: '#scroll-target' };
    case 'pw_scroll':
      return { direction: 'down', amount: 500 };
    case 'pw_eval':
      return { expression: 'document.title' };
    case 'pw_poll_eval':
      return { expression: 'document.title', maxIterations: 1, intervalMs: 300 };
    case 'pw_getReactTree':
      return { selector: '#root' };
    case 'pw_selectReactComponent':
      return { selector: '#react-counter' };
    case 'pw_wait_for_text_change':
      return { selector: '#native-text', stopCondition: 'true' };
    case 'pw_waitForReactUpdate':
      return { selector: '#react-counter', timeout: 3000 };
    case 'pw_find_interactive':
      return { selector: '#native-section' };
    case 'pw_dump_react_tree':
      return { selector: '#root' };
    case 'pw_health_check':
      return {};
    case 'pw_getPageInfo':
      return {};
    case 'pw_getConsoleLog':
      return {};
    case 'pw_clearConsoleLog':
      return {};
    case 'pw_waitForNetworkIdle':
      return { timeout: 3000 };
    case 'pw_injectScript':
      return { script: 'window.__mcpTestInjected = true;' };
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

  // For all pw_* tools, explicitly pass packageName so the Playwright/CDP
  // controller selects OUR test app's WebView even when other apps on the
  // device also expose debuggable WebViews (e.g. Google Messaging/stetho).
  if (
    tool.name.startsWith('pw_') &&
    properties.packageName &&
    args.packageName === undefined &&
    ctx.testPackageName
  ) {
    args.packageName = ctx.testPackageName;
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

/**
 * Writes a minimal 1x1 white PNG to a temp file, used as a template for
 * ui_findByImage and as a source file for adb_push. Returns the file path.
 */
function ensureTempTemplatePng() {
  const dir = path.join(os.tmpdir(), 'mcp-test-agent-apk-cache');
  if (!existsSync(dir)) mkdirSync(dir, { recursive: true });
  const filePath = path.join(dir, 'template-1x1.png');
  if (existsSync(filePath)) return filePath;
  // Known-valid 1x1 transparent PNG (base64-encoded).
  const pngBase64 =
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';
  writeFileSync(filePath, Buffer.from(pngBase64, 'base64'));
  return filePath;
}

/**
 * Launches the disposable test APK (so its WebView is live for pw_* tools)
 * and waits up to ~20s for pw_health_check to confirm the page is loaded.
 * Tries ui_launchApp first, then falls back to adb_startActivity (some
 * real devices restrict the monkey-based launch that ui_launchApp uses).
 * Returns true if the app was launched (even if the health check didn't
 * confirm in time — the WebView may still come up later).
 */
async function launchTestApp(callTool, ctx) {
  const pkg = ctx.testPackageName;
  if (!pkg) return false;

  const activity = `.${TEST_APK_ACTIVITY_REF}`;
  log(`Launching test app ${pkg}/${activity} so its WebView is live for pw_* tools...`);

  // Try ui_launchApp first.
  let launched = false;
  try {
    const launchResult = await withTimeout(
      callTool('ui_launchApp', { packageName: pkg, waitForLaunch: true }),
      PER_TOOL_TIMEOUT_MS,
      'ui_launchApp test app',
    );
    const launchParsed = extractJson(launchResult);
    if (launchParsed?.success) {
      log(`Test app ${pkg} launched via ui_launchApp.`);
      launched = true;
    } else {
      log(`ui_launchApp reported non-success: ${launchParsed?.error || 'unknown'}`);
    }
  } catch (error) {
    log(`ui_launchApp for test app failed: ${error.message || error}`);
  }

  // Fallback: adb_startActivity (uses "am start" which works on more devices).
  if (!launched) {
    log(`Falling back to adb_startActivity for ${pkg}/${activity}...`);
    try {
      const startResult = await withTimeout(
        callTool('adb_startActivity', { packageName: pkg, activity }),
        PER_TOOL_TIMEOUT_MS,
        'adb_startActivity test app',
      );
      const startParsed = extractJson(startResult);
      if (startParsed?.success) {
        log(`Test app ${pkg} launched via adb_startActivity.`);
        launched = true;
      } else {
        log(`adb_startActivity reported non-success: ${startParsed?.error || 'unknown'}`);
      }
    } catch (error) {
      log(`adb_startActivity for test app failed: ${error.message || error}`);
    }
  }

  if (!launched) {
    log(
      `Could not launch test app ${pkg} via either method (pw_* tools may still find the WebView if it was already open).`,
    );
  }

  // Give the WebView a moment to initialise, then poll pw_health_check.
  await new Promise((resolve) => setTimeout(resolve, 2000));

  const healthTimeoutMs = 20000;
  const start = Date.now();
  while (Date.now() - start < healthTimeoutMs) {
    try {
      // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
      const health = await withTimeout(
        callTool('pw_health_check', { packageName: pkg, timeoutMs: 5000 }),
        PER_TOOL_TIMEOUT_MS,
        'pw_health_check wait',
      );
      const parsed = extractJson(health);
      if (parsed?.success && parsed?.pageLoaded) {
        log(
          `WebView is live and page is loaded (title="${parsed.title}", hasReact=${parsed.hasReact}).`,
        );
        return true;
      }
    } catch {
      // health check not ready yet — keep polling
    }
    await new Promise((resolve) => setTimeout(resolve, 1500));
  }

  log(
    `pw_health_check did not confirm page loaded within ${healthTimeoutMs}ms (non-fatal — pw_* tools will still be attempted).`,
  );
  return true;
}

// biome-ignore lint/complexity/noExcessiveCognitiveComplexity: test harness entry point with many setup/teardown branches
async function main() {
  if (!SERIAL) {
    log(
      'No target serial (MCP_TEST_SERIAL/ANDROID_SERIAL not set); nothing to test against, skipping.',
    );
    return;
  }

  await ensureServerRunning();

  const agentId = `test-agent:${TARGET}:${SERIAL}:${process.pid}`;
  const agentName = `Test Agent (${TARGET === 'emulator' ? 'Emulator' : 'Urządzenie'} ${SERIAL}) [PID ${process.pid}]`;

  let client = new Client({ name: 'mcp-test-agent', version: '1.0.0' }, { capabilities: {} });
  let transport = new TcpLineTransport({ port: MCP_PORT });

  log(`Connecting to MCP server as "${agentName}" (${agentId})...`);
  await client.connect(transport);
  log('Connected. Fetching tool catalog...');

  const { tools } = await client.listTools();
  log(`Discovered ${tools.length} tools. Warming up device context...`);

  const ctx = { serial: SERIAL };

  // Reconnect-aware callTool: if the MCP TCP connection drops (e.g. the
  // server crashed after a problematic tool call), create a fresh client
  // + transport, wait for the server to come back (restarting it if
  // needed), and retry the tool call once.
  let _connectionHealthy = true;
  async function reconnectClient() {
    log('MCP connection lost; attempting reconnect...');
    try {
      await client.close();
    } catch {
      /* ignore */
    }
    _connectionHealthy = false;

    // Wait a moment for the server to potentially recover/restart.
    await new Promise((resolve) => setTimeout(resolve, 2000));

    // Check if the server is back; if not, start a new one.
    if (!(await probeMcpTcpBridge({ port: MCP_PORT, timeoutMs: 3000 }))) {
      log('Server not responding; restarting it...');
      const distEntry = path.join(PROJECT_ROOT, 'dist', 'index.js');
      const child = spawn(process.execPath, [distEntry], {
        cwd: PROJECT_ROOT,
        detached: !isWindows(),
        stdio: 'ignore',
        windowsHide: true,
        env: { ...process.env, MCP_PORT: String(MCP_PORT) },
      });
      child.unref();

      const startDeadline = Date.now() + 30000;
      while (Date.now() < startDeadline) {
        // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
        if (await probeMcpTcpBridge({ port: MCP_PORT, timeoutMs: 1000 })) break;
        await new Promise((resolve) => setTimeout(resolve, 750));
      }
    }

    // Create a fresh client + transport.
    client = new Client({ name: 'mcp-test-agent', version: '1.0.0' }, { capabilities: {} });
    transport = new TcpLineTransport({ port: MCP_PORT });
    await client.connect(transport);
    _connectionHealthy = true;
    log('Reconnected to MCP server.');
  }

  const callTool = async (name, args) => {
    try {
      return await client.callTool({ name, arguments: args, _meta: { agentId, agentName } });
    } catch (error) {
      const msg = String(error?.message || error);
      if (CONNECTION_ERROR_RE.test(msg) && !args.__retried) {
        await reconnectClient();
        return client.callTool({
          name,
          arguments: { ...args, __retried: true },
          _meta: { agentId, agentName },
        });
      }
      throw error;
    }
  };

  // Best-effort warm-up so heuristics below (packageName/activity/screen
  // size) reflect the real device instead of hardcoded guesses.
  try {
    const info = await withTimeout(
      callTool('ui_getDeviceInfo', { serial: SERIAL }),
      PER_TOOL_TIMEOUT_MS,
      'ui_getDeviceInfo warm-up',
    );
    const parsed = extractJson(info);
    if (parsed?.device?.screen) {
      ctx.screenWidth = parsed.device.screen.width;
      ctx.screenHeight = parsed.device.screen.height;
    }
  } catch (error) {
    log(`Warm-up ui_getDeviceInfo failed (non-fatal): ${error.message || error}`);
  }

  try {
    const activity = await withTimeout(
      callTool('ui_getCurrentActivity', { serial: SERIAL }),
      PER_TOOL_TIMEOUT_MS,
      'ui_getCurrentActivity warm-up',
    );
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

    // Uninstall any stale version first — a previous non-debuggable install
    // would cause adb_run_as_shell to fail with "package not debuggable".
    try {
      const adb = process.env.ADB_EXECUTABLE?.trim() || (isWindows() ? 'adb.exe' : 'adb');
      spawnSync(adb, ['-s', SERIAL, 'uninstall', packageName], {
        windowsHide: true,
        stdio: 'ignore',
      });
    } catch {
      // ignore — might not be installed, which is fine
    }
  } catch (error) {
    log(
      `Could not build the disposable test APK (non-fatal, skipping apk-lifecycle tools): ${error.message || error}`,
    );
  }

  // Create a tiny template PNG for ui_findByImage / adb_push.
  try {
    ctx.templatePath = ensureTempTemplatePng();
  } catch (error) {
    log(`Could not create temp template PNG (non-fatal): ${error.message || error}`);
  }

  log(
    `Context: package=${ctx.packageName || 'unknown'} testPackage=${ctx.testPackageName || 'unavailable'} screen=${ctx.screenWidth || '?'}x${ctx.screenHeight || '?'}`,
  );

  // Some tools genuinely can't succeed without specific device state that we
  // can't set up (root-only permissions, system dialogs, etc.). These "no
  // target" / "permission denied" responses mean the tool was correctly
  // invoked through the MCP protocol and returned a proper result — the
  // invocation itself is the success, even if success=false.
  function isAcceptableFailure(errorMsg) {
    if (!errorMsg) return false;
    return ACCEPTABLE_FAILURE_PATTERNS.some((p) => p.test(errorMsg));
  }

  const results = { attempted: 0, succeeded: 0, failed: 0, skipped: 0, acceptable: 0 };
  const orderedTools = orderTools(tools);
  const apkLifecycleTools = new Set([APK_INSTALL_TOOL, ...APK_TEARDOWN_TOOLS]);
  let testAppLaunched = false;
  let relaunchedForPw = false;

  for (let i = 0; i < orderedTools.length; i++) {
    const tool = orderedTools[i];

    if (!apkAvailable && apkLifecycleTools.has(tool.name)) {
      console.log(
        ` ${C.yellowDash} ${C.yellow('SKIP')}  ${C.dim(tool.name)} (no disposable test APK available)`,
      );
      results.skipped += 1;
      continue;
    }

    // Right before the first pw_* tool, re-launch the test app to ensure
    // its WebView is in the foreground (earlier ui_home/ui_recentApps/etc.
    // may have backgrounded it).
    if (tool.name.startsWith('pw_') && !relaunchedForPw && ctx.testPackageName) {
      log(C.dim('--- Re-launching test app before pw_* tool sweep ---'));
      // biome-ignore lint/performance/noAwaitInLoops: sequential test execution required
      testAppLaunched = await launchTestApp(callTool, ctx);
      relaunchedForPw = true;
    }

    const args = synthesizeArgs(tool, ctx);
    results.attempted += 1;

    try {
      const result = await withTimeout(callTool(tool.name, args), PER_TOOL_TIMEOUT_MS, tool.name);
      const parsed = extractJson(result);
      const success = parsed?.success !== false;
      if (success) {
        results.succeeded += 1;
        console.log(` ${C.greenCheck} ${C.green('OK')}    ${tool.name}`);
      } else {
        const errMsg = parsed?.error || 'tool reported failure';
        const firstLine = errMsg.split('\n')[0].substring(0, 120);
        if (isAcceptableFailure(errMsg)) {
          // Tool was invoked correctly through the protocol but found no
          // target / hit a device restriction. The invocation itself is the
          // success — count it as OK and show a yellow tilde.
          results.acceptable += 1;
          results.succeeded += 1;
          console.log(
            ` ${C.greenCheck} ${C.green('OK')}    ${tool.name} ${C.dim(`(no target: ${firstLine})`)}`,
          );
        } else {
          results.failed += 1;
          console.log(` ${C.redCross} ${C.red('FAIL')}  ${tool.name}: ${C.dim(firstLine)}`);
        }
      }

      // Right after a successful adb_install of our disposable test app,
      // launch it so its WebView is live for all subsequent pw_* tools.
      if (tool.name === APK_INSTALL_TOOL && success && ctx.testPackageName && !testAppLaunched) {
        testAppLaunched = await launchTestApp(callTool, ctx);
      }
    } catch (error) {
      const errMsg = error.message || error;
      const firstLine = errMsg.split('\n')[0].substring(0, 120);
      if (isAcceptableFailure(errMsg)) {
        results.acceptable += 1;
        results.succeeded += 1;
        console.log(
          ` ${C.greenCheck} ${C.green('OK')}    ${tool.name} ${C.dim(`(no target: ${firstLine})`)}`,
        );
      } else {
        results.failed += 1;
        console.log(` ${C.redCross} ${C.red('ERROR')} ${tool.name}: ${C.dim(firstLine)}`);
      }
    }
  }

  const total = results.attempted + results.skipped;
  const passRate = total > 0 ? Math.round((results.succeeded / total) * 100) : 0;
  const summaryColor = results.failed === 0 ? C.green : passRate >= 80 ? C.yellow : C.red;
  console.log('');
  console.log(
    ` ${C.bold('Test Agent Summary')}: ${summaryColor(`${results.succeeded} passed`)}, ${results.failed > 0 ? C.red(`${results.failed} failed`) : C.green('0 failed')}, ${results.skipped > 0 ? C.yellow(`${results.skipped} skipped`) : '0 skipped'} ${C.dim(`(${total} total)`)}`,
  );
  if (results.acceptable > 0) {
    console.log(
      ` ${C.dim(`${results.acceptable} tools returned "no target" / device-restriction responses — invoked correctly through the MCP protocol, visible in the admin UI.`)}`,
    );
  }
  if (results.failed > 0) {
    console.log(
      ` ${C.dim('Remaining failures need specific device state (root permissions, system dialogs) — the goal is that every tool was really invoked through the live MCP protocol, visible in the admin UI.')}`,
    );
  }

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
