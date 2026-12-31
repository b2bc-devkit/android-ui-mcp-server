import { expect, test } from '@playwright/test';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { adb, ensureDevice, McpDeviceClient, readCoverage, resetCoverageFile } from './device.js';

/**
 * Deterministic end-to-end coverage of every MCP tool against a real
 * emulator running the project test app (`e2e/test-app`).
 *
 * Design rules that keep this suite deterministic:
 *
 * 1. ONE device, chosen once. A running emulator is preferred; when nothing
 *    is connected but an AVD exists, the first one is booted. When neither
 *    is available the whole suite skips with an explicit reason — the same
 *    machine always produces the same outcome.
 * 2. Known app state. The test app is built from `e2e/test-app` sources
 *    (content-hashed, rebuilt only when inputs change), installed fresh and
 *    every interactive test resets it with force-stop + launch before
 *    driving the UI. Assertions key on stable ids/labels from the app's own
 *    layout, never on pixel positions that depend on the host theme — and
 *    coordinates that must be positional are derived from the live display
 *    metrics of the device under test.
 * 3. Ordered, serial steps inside `describe.serial` — device state is
 *    inherently sequential, so the suite declares that honestly instead of
 *    hiding ordering bugs behind retries (retries are disabled project-wide).
 * 4. Self-enforcing coverage. The final test diffs the live `tools/list`
 *    catalogue against the tools actually invoked during the run — adding a
 *    tool without extending this spec fails the suite.
 *
 * Runtime is dominated by device round-trips (~5–10 minutes on a warm
 * emulator); individual steps use bounded, condition-based waits.
 */

const PKG = 'com.example.mcptestapp';
const ACTIVITY = `${PKG}/.MainActivity`;

let serial: string | null = null;
let skipReason: string | null = null;
let client: McpDeviceClient;
let advertisedTools: string[] = [];

function requireSerial(): string {
  if (!serial) throw new Error('device serial not initialised — beforeAll did not complete');
  return serial;
}

interface ToolResult {
  success?: boolean;
  error?: string;
  [key: string]: unknown;
}

async function tool(name: string, args: Record<string, unknown> = {}, timeoutMs = 30_000) {
  return client.callTool<ToolResult>(name, { serial: requireSerial(), ...args }, timeoutMs);
}

/// Assert the tool reports success and return the payload for further
/// semantic assertions. Failing calls include the server error in the
/// expect diff, which is where the real debugging signal lives.
async function ok(name: string, args: Record<string, unknown> = {}, timeoutMs = 30_000) {
  const result = await tool(name, args, timeoutMs);
  expect(result.error ?? null, `${name} error`).toBeNull();
  expect(result.success, `${name} success`).toBe(true);
  return result;
}

/// Reset the test app to its native home screen — the deterministic entry
/// state for every UI-interacting test.
async function resetApp(timeoutMs = 30_000): Promise<void> {
  adb(['-s', requireSerial(), 'shell', 'am', 'force-stop', PKG]);
  const result = await ok('ui_launch_app', { package: PKG }, timeoutMs);
  expect(result).toBeTruthy();
  // Wait for the launcher settle: the status line text is part of the
  // initial layout, so once it is queryable the screen is interactive.
  await ok(
    'ui_wait_for_element',
    { xpath: "//node[contains(@text,'Status')]", timeoutMs: 10_000 },
    timeoutMs,
  );
}

async function openWebView(timeoutMs = 30_000): Promise<void> {
  await resetApp(timeoutMs);
  await ok('ui_click_by_text', { text: 'Open WebView' }, timeoutMs);
  // The WebView renders the React bundle — the title appears once JS ran.
  await ok(
    'ui_wait_for_element',
    { xpath: "//node[contains(@text,'React')]", timeoutMs: 10_000 },
    timeoutMs,
  );
}

/// Deterministic entry state for every WebView-dependent test: relaunch the
/// app, open the WebView activity and establish a fresh CDP session. Tests
/// must never depend on session state surviving from an earlier test —
/// navigation, force-stops and target churn all invalidate it.
async function ensureWebViewSession(timeoutMs = 120_000): Promise<void> {
  await openWebView(timeoutMs);
  await connectWebView(60_000);
}

async function connectWebView(timeoutMs = 30_000) {
  const list = await ok('ui_webview', { command: 'list' }, timeoutMs);
  const webviews = (list.webviews as Array<Record<string, unknown>> | undefined) ?? [];
  expect(webviews.length, 'at least one debuggable WebView').toBeGreaterThan(0);
  const target = webviews.find((w) => String(w.packageName ?? '').includes(PKG)) ?? webviews[0];
  const connected = await ok(
    'ui_webview',
    {
      command: 'connect',
      socketName: target.socketName ?? target.socket,
      packageName: target.packageName,
      pid: target.pid,
    },
    timeoutMs,
  );
  expect(connected.success).toBe(true);
  return target;
}

// No serial-mode dependency chain: every test re-establishes its own device
// state, so one failure must not mask the coverage signal of the rest. The
// project config already pins workers:1, which sequences execution.
test.describe('MCP tools on a real device', () => {
  test.beforeAll(async () => {
    test.setTimeout(300_000);
    serial = await ensureDevice();
    if (!serial) {
      skipReason =
        'no Android device connected and no AVD available — install the Android SDK, ' +
        'create an emulator or connect a device to run the device e2e suite';
      return;
    }

    // Build + install the test app from project sources.
    const { buildTestApp } = await import('../scripts/buildTestApp.mjs');
    const { apk, rebuilt } = buildTestApp();
    console.log(`[e2e-device] test app ${rebuilt ? 'rebuilt' : 'up to date'}: ${apk}`);
    adb(['-s', serial, 'install', '-r', apk], 120_000);
    adb(['-s', serial, 'shell', 'am', 'force-stop', PKG]);

    resetCoverageFile();
    client = new McpDeviceClient();
    await client.connect();
    advertisedTools = await client.listTools();
    expect(advertisedTools.length).toBe(83);
  });

  test.afterAll(async () => {
    // Best-effort device hygiene: drop the webview CDP session, stop the app
    // and restore USB transport if the wifi test flipped it.
    try {
      if (client) {
        await client.callTool('ui_webview', { command: 'disconnect' }, 10_000).catch(() => {});
        client.close();
      }
    } catch {
      // teardown must never fail the suite
    }
    if (serial) {
      try {
        adb(['-s', serial, 'shell', 'am', 'force-stop', PKG], 10_000);
      } catch {
        // device may already be gone — fine
      }
      try {
        adb(['usb'], 10_000);
      } catch {
        // already on USB transport
      }
    }
  });

  test('device is available or the suite skips deterministically', () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    expect(serial).toBeTruthy();
    expect(advertisedTools.length).toBe(83);
  });

  // ── ADB core ────────────────────────────────────────────────────────

  test('adb core: devices, shell, logcat, app inspection', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(120_000);

    const devices = await ok('adb_devices');
    const list = (devices.devices as Array<{ serial?: string }> | undefined) ?? [];
    expect(list.some((d) => d.serial === requireSerial())).toBe(true);

    const echo = await ok('adb_shell', { command: 'echo mcp-e2e-marker' });
    expect(String(echo.output ?? echo.stdout ?? '')).toContain('mcp-e2e-marker');

    const sdk = await ok('adb_shell', { command: 'getprop ro.build.version.sdk' });
    expect(Number(String(sdk.output ?? sdk.stdout ?? '0').trim())).toBeGreaterThan(0);

    const logcat = await ok('adb_logcat', { count: 5 });
    expect(logcat.success).toBe(true);

    adb(['-s', requireSerial(), 'shell', 'am', 'force-stop', PKG]);
    await ok('ui_launch_app', { package: PKG });

    const appInfo = await ok('adb_get_app_info', { package: PKG });
    expect(JSON.stringify(appInfo)).toContain(PKG);

    const permissions = await ok('adb_get_permissions', { package: PKG });
    expect(JSON.stringify(permissions).toLowerCase()).toContain('internet');

    const memory = await ok('adb_get_memory_usage', { package: PKG });
    expect(memory.success).toBe(true);

    const appLogs = await ok('adb_app_logs', { package: PKG, count: 5 });
    expect(appLogs.success).toBe(true);
  });

  test('adb core: activity start, broadcast, run-as, permissions', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(120_000);

    const started = await ok('adb_start_activity', { component: ACTIVITY });
    expect(started.success).toBe(true);

    const broadcast = await ok('adb_broadcast_intent', {
      action: `${PKG}.TEST_ACTION`,
    });
    expect(broadcast.success).toBe(true);

    const runAs = await tool('adb_run_as_shell', {
      package: PKG,
      command: 'echo runas-ok',
    });
    // run-as requires a debuggable package — the test app is debuggable, so
    // this must succeed; on unusual emulator builds tolerate the honest
    // error but never a silent success.
    if (runAs.success) {
      expect(String(runAs.output ?? runAs.stdout ?? '')).toContain('runas-ok');
    } else {
      expect(String(runAs.error)).toMatch(/run-as|debuggable|package/i);
    }

    const granted = await ok('adb_set_permission', {
      package: PKG,
      permission: 'android.permission.POST_NOTIFICATIONS',
      action: 'grant',
    });
    expect(granted.success).toBe(true);
    const revoked = await ok('adb_set_permission', {
      package: PKG,
      permission: 'android.permission.POST_NOTIFICATIONS',
      action: 'revoke',
    });
    expect(revoked.success).toBe(true);

    const uiGranted = await ok('ui_grant_permission', {
      package: PKG,
      permission: 'android.permission.CAMERA',
    });
    expect(uiGranted.success).toBe(true);
  });

  test('adb core: push/pull roundtrip, forward/reverse', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(120_000);

    const pushSource = path.join(os.tmpdir(), 'mcp-e2e-push.txt');
    const pullTarget = path.join(os.tmpdir(), 'mcp-e2e-pull.txt');
    const marker = `mcp-e2e-${Date.now()}`;
    fs.writeFileSync(pushSource, marker);
    if (fs.existsSync(pullTarget)) fs.unlinkSync(pullTarget);

    await ok('adb_push', {
      localPath: pushSource.replace(/\\/g, '/'),
      remotePath: '/sdcard/mcp-e2e-push.txt',
    });
    await ok('adb_pull', {
      remotePath: '/sdcard/mcp-e2e-push.txt',
      localPath: pullTarget.replace(/\\/g, '/'),
    });
    expect(fs.readFileSync(pullTarget, 'utf8')).toBe(marker);

    const forward = await ok('adb_forward_port', { local: 'tcp:19227', remote: 'tcp:19227' });
    expect(forward.success).toBe(true);
    const reverse = await ok('adb_reverse_port', { remote: 'tcp:19228', local: 'tcp:19228' });
    expect(reverse.success).toBe(true);
    // Clean up the forwarding rules so later tests see a pristine device.
    adb(['-s', requireSerial(), 'forward', '--remove', 'tcp:19227']);
    adb(['-s', requireSerial(), 'reverse', '--remove', 'tcp:19228']);
  });

  test('adb screenshot: plain capture plus transform fidelity', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(120_000);

    const plain = await ok('adb_screenshot', {});
    const plainData = String(plain.base64 ?? '');
    expect(plainData.length).toBeGreaterThan(1_000);

    const transformed = await ok('adb_screenshot', {
      scale: 0.5,
      quality: 60,
      region: { x: 0, y: 0, width: 200, height: 200 },
    });
    const jpegData = String(transformed.base64 ?? '');
    expect(jpegData.length).toBeGreaterThan(100);
    // JPEG magic when decoded — the transform pipeline produces JPEG for
    // quality-constrained captures.
    const bytes = Buffer.from(jpegData, 'base64');
    expect(bytes[0]).toBe(0xff);
    expect(bytes[1]).toBe(0xd8);
    // A 200px-region half-scale JPEG must be dramatically smaller than the
    // full-screen PNG capture.
    expect(jpegData.length).toBeLessThan(plainData.length);
  });

  // ── Native UI (UiAutomator2) ────────────────────────────────────────

  test('ui inspection: device info, tree, clickable elements, xpath search', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    // First UiAutomator2 call boots the instrumentation server on the
    // device — allow for the one-time install + start.
    test.setTimeout(180_000);
    await resetApp(120_000);

    const activity = await ok('ui_get_current_activity');
    expect(JSON.stringify(activity)).toContain('mcptestapp');

    const info = await ok('ui_get_device_info');
    expect(JSON.stringify(info)).toMatch(/sdk|model|brand/i);

    const sizeLine = await ok('adb_shell', { command: 'wm size' });
    const sizeMatch = /(\d+)x(\d+)/.exec(String(sizeLine.output ?? ''));
    expect(sizeMatch, `wm size output: ${String(sizeLine.output)}`).toBeTruthy();
    const width = Number(sizeMatch?.[1] ?? 0);
    const height = Number(sizeMatch?.[2] ?? 0);
    expect(width).toBeGreaterThan(0);
    expect(height).toBeGreaterThan(0);

    const tree = await ok('ui_get_ui_tree');
    expect(JSON.stringify(tree)).toMatch(/primary button/i);

    const clickables = await ok('ui_get_clickable_elements');
    expect(JSON.stringify(clickables)).toMatch(/primary button/i);

    const found = await ok('ui_find_elements', { xpath: "//node[@clickable='true']" });
    const elements = (found.elements as unknown[] | undefined) ?? [];
    expect(elements.length).toBeGreaterThan(0);
  });

  test('ui interaction: click by text, input, clear, bounds, highlight', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await resetApp(120_000);

    await ok('ui_click_by_text', { text: 'Primary Button' });
    const tree = await ok('ui_get_ui_tree');
    expect(JSON.stringify(tree)).toContain('Primary clicked');

    await ok('ui_click_by_text', { text: 'Type here' });
    await ok('ui_input_text', { text: 'mcp-e2e-input' });
    const treeAfterInput = await ok('ui_get_ui_tree');
    expect(JSON.stringify(treeAfterInput)).toContain('mcp-e2e-input');

    await ok('ui_clear_text');
    const treeAfterClear = await ok('ui_get_ui_tree');
    expect(JSON.stringify(treeAfterClear)).not.toContain('mcp-e2e-input');

    const bounds = await ok('ui_get_element_bounds', {
      xpath: '//node[contains(@text,"PRIMARY")]',
    });
    expect(JSON.stringify(bounds)).toMatch(/\d/);

    const highlight = await ok('ui_highlight_element', { xpath: "//node[@clickable='true']" });
    expect(highlight.success).toBe(true);
  });

  test('ui interaction: direct click, key events, home/back/recents, rotate', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await resetApp(120_000);

    // Positional click derived from the element's own bounds — resolution
    // independent by construction.
    const bounds = await ok('ui_get_element_bounds', {
      xpath: '//node[contains(@text,"SECONDARY")]',
    });
    const raw = JSON.stringify(bounds);
    const match = /\[\[(\d+),(\d+)\],\[(\d+),(\d+)\]\]/.exec(raw);
    expect(match, `bounds format in ${raw}`).toBeTruthy();
    if (match) {
      const cx = (Number(match[1]) + Number(match[3])) / 2;
      const cy = (Number(match[2]) + Number(match[4])) / 2;
      await ok('ui_click', { x: Math.round(cx), y: Math.round(cy) });
      // Condition-based wait — dumping during the accessibility event storm
      // a click triggers is exactly when uiautomator flakes.
      await ok('ui_wait_for_element', {
        xpath: "//node[contains(@text,'Secondary clicked')]",
        timeoutMs: 10_000,
      });
      const tree = await ok('ui_get_ui_tree');
      expect(JSON.stringify(tree)).toContain('Secondary clicked');
    }

    await ok('ui_press_key', { keycode: 'KEYCODE_HOME' });
    await ok('ui_press_key', { keycode: 'KEYCODE_BACK' });
    await ok('ui_home');
    await ok('ui_recent_apps');
    await resetApp(120_000);

    const rotate = await tool('ui_rotate', { direction: 'landscape' });
    expect(rotate.success).toBe(true);
    const rotateBack = await tool('ui_rotate', { direction: 'portrait' });
    expect(rotateBack.success).toBe(true);
    await ok('ui_back');
  });

  test('ui scrolling: swipe, scroll_to finds off-screen content', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await resetApp(120_000);

    const sizeResult = await ok('adb_shell', { command: 'wm size' });
    const sizeMatch2 = /(\d+)x(\d+)/.exec(String(sizeResult.output ?? ''));
    const width = Number(sizeMatch2?.[1] ?? 320);
    const height = Number(sizeMatch2?.[2] ?? 640);

    await ok('ui_swipe', {
      x1: Math.round(width / 2),
      y1: Math.round(height * 0.8),
      x2: Math.round(width / 2),
      y2: Math.round(height * 0.3),
      durationMs: 300,
    });

    const scrolled = await ok('ui_scroll_to', {
      xpath: "//node[@text='Scroll Target Item']",
    });
    expect(scrolled.success).toBe(true);
    const tree = await ok('ui_get_ui_tree');
    expect(JSON.stringify(tree)).toContain('Scroll Target Item');
  });

  test('ui dialog: show and dismiss', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await resetApp(120_000);

    await ok('ui_click_by_text', { text: 'Show Dialog' });
    // The dialog animates in as a separate window — wait for its title
    // instead of racing the render.
    await ok('ui_wait_for_element', {
      xpath: "//node[contains(@text,'Test Dialog')]",
      timeoutMs: 10_000,
    });
    const withDialog = await ok('ui_get_ui_tree');
    expect(JSON.stringify(withDialog)).toContain('Test Dialog');

    const dismissed = await ok('ui_dismiss_dialog');
    expect(dismissed.success).toBe(true);
  });

  test('ui clipboard: set/get roundtrip', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await resetApp(120_000);

    const marker = `mcp-clip-${Date.now()}`;
    await ok('ui_set_clipboard', { text: marker });
    const read = await ok('ui_get_clipboard');
    expect(JSON.stringify(read)).toContain(marker);
  });

  test('ui screenshots: region, element, find_by_image template match', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await resetApp(120_000);

    const region = await ok('ui_screenshot_region', { x: 0, y: 0, width: 300, height: 300 });
    const regionData = String(region.base64 ?? '');
    expect(regionData.length).toBeGreaterThan(500);

    const element = await ok('ui_screenshot_element', { xpath: "//node[@clickable='true']" });
    const elementData = String(element.base64 ?? '');
    expect(elementData.length).toBeGreaterThan(100);

    // Feed the element capture back as the template — a perfect match must
    // be found with maximal confidence.
    const found = await ok('ui_find_by_image', { templateBase64: elementData });
    const confidence = Number(found.confidence ?? 0);
    expect(confidence).toBeGreaterThan(0.9);
  });

  test('ui ocr: real text or honest environment error', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await resetApp(120_000);

    const ocr = await tool('ui_ocr', {}, 60_000);
    if (ocr.success) {
      // Tesseract available — the capture must contain real screen text.
      expect(JSON.stringify(ocr)).toMatch(/primary|status|button/i);
    } else {
      // Deterministic honest failure: tesseract missing on the host.
      expect(String(ocr.error)).toMatch(/tesseract/i);
    }
  });

  test('ui play_actions and record_actions round trip', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await resetApp(120_000);

    // Positional click derived from the button bounds — resolution independent.
    const buttonBounds = await ok('ui_get_element_bounds', {
      xpath: '//node[contains(@text,"PRIMARY")]',
    });
    const boundsMatch = /\[\[(\d+),(\d+)\],\[(\d+),(\d+)\]\]/.exec(JSON.stringify(buttonBounds));
    expect(boundsMatch, 'primary button bounds').toBeTruthy();
    const cx = Math.round((Number(boundsMatch?.[1]) + Number(boundsMatch?.[3])) / 2);
    const cy = Math.round((Number(boundsMatch?.[2]) + Number(boundsMatch?.[4])) / 2);
    const played = await ok('ui_play_actions', {
      actions: [
        { type: 'click', x: cx, y: cy },
        { type: 'wait', durationMs: 300 },
      ],
    });
    expect(played.success).toBe(true);
    await ok('ui_wait_for_element', {
      xpath: "//node[contains(@text,'Primary clicked')]",
      timeoutMs: 10_000,
    });
    const tree = await ok('ui_get_ui_tree');
    expect(JSON.stringify(tree)).toContain('Primary clicked');

    const recorded = await tool('ui_record_actions', {}, 30_000);
    // The backend documents recording as a dashboard-side feature: the MCP
    // tool answers honestly with recording=false rather than pretending.
    expect(recorded.success).toBe(true);
    expect(String(JSON.stringify(recorded))).toContain('recording');
  });

  test('ui waits: wait_for_element and wait_for_activity', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    adb(['-s', requireSerial(), 'shell', 'am', 'force-stop', PKG]);

    const launchPromise = ok('ui_launch_app', { package: PKG });
    await launchPromise;
    const waited = await ok('ui_wait_for_element', {
      xpath: "//node[contains(@text,'Status')]",
      timeoutMs: 10_000,
    });
    expect(waited.success).toBe(true);

    const activityWait = await ok('ui_wait_for_activity', {
      activity: '.MainActivity',
      timeoutMs: 5_000,
    });
    expect(activityWait.success).toBe(true);
  });


  // ── WebView (CDP via ui_webview) ────────────────────────────────────

  test('webview: connect, evaluate, content extraction', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await openWebView(120_000);
    await connectWebView(60_000);

    const evaluated = await ok('ui_webview', {
      command: 'evaluate',
      script: 'document.title',
    });
    expect(JSON.stringify(evaluated)).toContain('MCP React Test Page');

    const text = await ok('ui_webview', { command: 'getText' });
    expect(JSON.stringify(text)).toContain('MCP React Test Page');

    const source = await ok('ui_webview', { command: 'getSource' });
    expect(JSON.stringify(source)).toContain('primary-button');

    const queried = await ok('ui_webview', {
      command: 'querySelector',
      selector: '#status',
    });
    expect(JSON.stringify(queried)).toContain('React Ready');

    const found = await ok('ui_webview', {
      command: 'findByText',
      text: 'React Button',
    });
    expect(found.success).toBe(true);
  });

  test('webview: click/type interactions, console capture, navigation', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await ensureWebViewSession();

    // Click the React button through the WebView command surface.
    await ok('ui_webview', { command: 'click', selector: '#primary-button' });
    const afterClick = await ok('ui_webview', {
      command: 'evaluate',
      script: "document.getElementById('click-count').textContent",
    });
    expect(JSON.stringify(afterClick)).toContain('1');

    await ok('ui_webview', {
      command: 'type',
      selector: '#react-input',
      text: 'wv-typed',
    });

    // The app logs on mount and interaction — the console surface must
    // reflect real entries, then clear honestly.
    const consoleLog = await ok('ui_webview', { command: 'getConsoleLog' });
    expect(JSON.stringify(consoleLog).length).toBeGreaterThan(2);
    await ok('ui_webview', { command: 'clearConsoleLog' });

    const screenshot = await ok('ui_webview', { command: 'screenshot' });
    const shotData = String(screenshot.base64 ?? '');
    expect(shotData.length).toBeGreaterThan(1_000);

    // Navigation must survive — then navigate back for the next tests.
    await ok('ui_webview', { command: 'navigate', url: 'about:blank' }, 60_000);
    const blank = await ok('ui_webview', {
      command: 'evaluate',
      script: 'document.body.innerHTML',
    });
    expect(JSON.stringify(blank)).not.toContain('primary-button');
    await ok(
      'ui_webview',
      { command: 'navigate', url: 'file:///android_asset/index.html' },
      60_000,
    );
    // navigate returns before the load finishes — poll for completion.
    // Payload re-injection after navigation was a regression, so this poll
    // doubles as its coverage: pw_poll_eval is itself payload-backed.
    const loaded = await ok('pw_poll_eval', {
      expression: "document.readyState === 'complete'",
      timeoutMs: 10_000,
    });
    expect(loaded.success).toBe(true);
  });

  test('webview: disconnect and reconnect are clean', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await ensureWebViewSession();
    const disconnected = await ok('ui_webview', { command: 'disconnect' });
    expect(disconnected.success).toBe(true);
    await connectWebView(60_000);
    const evaluated = await ok('ui_webview', {
      command: 'evaluate',
      script: 'document.title',
    });
    expect(JSON.stringify(evaluated)).toContain('MCP React Test Page');
  });

  // ── Playwright surface (pw_*) ───────────────────────────────────────

  test('pw introspection: health, info, eval, query, text', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await ensureWebViewSession();

    const health = await ok('pw_health_check');
    expect(health.success).toBe(true);

    const info = await ok('pw_get_page_info');
    expect(JSON.stringify(info)).toContain('MCP React Test Page');

    const ready = await ok('pw_eval', { expression: 'document.readyState' });
    expect(JSON.stringify(ready)).toMatch(/complete|interactive/);

    const body = await ok('pw_query_selector', { selector: 'body' });
    expect(body.success).toBe(true);

    const buttons = await ok('pw_query_selector_all', { selector: 'button' });
    expect(JSON.stringify(buttons)).toContain('primary-button');
    // Regression coverage: elements must be a real array and count must
    // match it — the controller used to double-encode the payload, which
    // zeroed the count. The page renders two buttons.
    const elementsValue = (buttons as { elements?: unknown }).elements;
    expect(Array.isArray(elementsValue), 'elements is a real array').toBe(true);
    expect(Number((buttons as { count?: unknown }).count)).toBe(2);

    const text = await ok('pw_get_text', { selector: '#status' });
    expect(JSON.stringify(text)).toContain('React');

    const interactive = await ok('pw_find_interactive');
    expect(JSON.stringify(interactive)).toContain('primary-button');
  });

  test('pw react introspection: tree, dump, fiber key, select', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await ensureWebViewSession();

    const tree = await ok('pw_get_react_tree', { selector: '#primary-button' });
    expect(tree.success).toBe(true);
    expect(JSON.stringify(tree)).toContain('reactTree');

    const dump = await ok('pw_dump_react_tree', { selector: '#primary-button' });
    expect(JSON.stringify(dump)).toContain('button');

    const fiber = await ok('pw_get_react_fiber_key', { selector: '#primary-button' });
    expect(fiber.success).toBe(true);

    const selected = await ok('pw_select_react_component', { selector: '#primary-button' });
    expect(selected.success).toBe(true);
  });

  test('pw console: collect, inject, poll, clear', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await ensureWebViewSession();

    // The console hook is installed when the payload is injected, so entries
    // from page load (like the mount log) predate capture. Generate a fresh
    // entry instead — deterministic regardless of injection timing.
    const probe = `e2e-console-probe-${Date.now()}`;
    await ok('pw_eval', { expression: `console.log('${probe}')` });
    const log = await ok('pw_get_console_log');
    expect(JSON.stringify(log)).toContain(probe);
    const logsValue = (log as { logs?: unknown }).logs;
    expect(Array.isArray(logsValue), 'logs is a real array').toBe(true);
    expect(Number((log as { count?: unknown }).count)).toBeGreaterThan(0);

    await ok('pw_inject_script', { script: 'window.__mcpProbe = 42;' });
    const polled = await ok('pw_poll_eval', {
      expression: 'window.__mcpProbe === 42',
      timeoutMs: 4_000,
    });
    expect(polled.success).toBe(true);

    const cleared = await ok('pw_clear_console_log');
    expect(cleared.success).toBe(true);
  });

  test('pw interaction: react click/type, fill, set_value', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await ensureWebViewSession();

    await ok('pw_wait_for_selector', { selector: '#primary-button', timeoutMs: 8_000 });

    await ok('pw_react_click', { selector: '#primary-button' });
    const count = await ok('pw_eval', {
      expression: "document.getElementById('click-count').textContent",
    });
    expect(JSON.stringify(count)).toContain('1');

    await ok('pw_react_set_input', { selector: '#react-input', value: 'react-controlled' });
    const inputState = await ok('pw_eval', {
      expression: "document.getElementById('status').textContent",
    });
    expect(JSON.stringify(inputState)).toContain('Input:react-controlled');

    await ok('pw_fill', { selector: '#react-input', value: 'fill-value' });
    await ok('pw_set_value', { selector: '#react-input', value: 'set-value' });
    const inputValue = await ok('pw_eval', {
      expression: "document.getElementById('react-input').value",
    });
    expect(JSON.stringify(inputValue)).toContain('set-value');

    await ok('pw_click', { selector: '#primary-button' });
  });

  test('pw keyboard/press and scroll family', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await ensureWebViewSession();

    await ok('pw_press', { key: 'Tab' });
    await ok('pw_scroll', { x: 0, y: 300 });
    await ok('pw_scroll_to', { x: 0, y: 0 });
    const intoView = await ok('pw_scroll_into_view', { selector: '#scroll-target' });
    expect(intoView.success).toBe(true);
    // Scrolled into view means the target viewport offset shrinks towards 0.
    const offset = await ok('pw_eval', {
      expression:
        "Math.abs(document.getElementById('scroll-target').getBoundingClientRect().top) < window.innerHeight",
    });
    expect(JSON.stringify(offset)).toContain('true');
  });

  test('pw waits: selector, network idle, react update, text change', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);
    await ensureWebViewSession();

    await ok('pw_wait_for_selector', { selector: '#delayed-button', timeoutMs: 5_000 });
    await ok('pw_wait_for_network_idle', { timeoutMs: 5_000 });

    // The regression this suite exists for: the wait must not hold the
    // session lock while the trigger click runs — trigger concurrently.
    const waitPromise = tool('pw_wait_for_react_update', {
      selector: '#root',
      timeoutMs: 8_000,
    });
    await new Promise((resolve) => setTimeout(resolve, 300));
    await ok('pw_react_click', { selector: '#delayed-button' });
    const waited = await waitPromise;
    expect(waited.error ?? null, 'pw_wait_for_react_update error').toBeNull();
    expect(waited.success, 'react update detected while clicking concurrently').toBe(true);

    // Text-change wait — the delayed update flips the status text. Reset
    // the page state with a fresh session instead of in-place navigation.
    await ensureWebViewSession();
    await ok('pw_wait_for_selector', { selector: '#delayed-button', timeoutMs: 8_000 });
    const changePromise = tool('pw_wait_for_text_change', {
      selector: '#status',
      originalText: 'React Waiting',
      timeoutMs: 8_000,
    });
    await new Promise((resolve) => setTimeout(resolve, 300));
    await ok('pw_react_click', { selector: '#delayed-button' });
    const changed = await changePromise;
    expect(changed.error ?? null, 'pw_wait_for_text_change error').toBeNull();
    expect(changed.success, 'text change detected').toBe(true);
  });

  // ── Misc: diagnostics, hot reload, install lifecycle, wifi ──────────

  test('diag_logs returns invocation history', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(60_000);

    const logs = await client.callTool<ToolResult>('diag_logs', { count: 10 });
    expect(logs.success).toBe(true);
    // Earlier steps already ran tools — the diagnostics surface must
    // reflect them (the exact rendering is a string payload).
    expect(JSON.stringify(logs).length).toBeGreaterThan(10);
  });

  test('install lifecycle: uninstall, install, launch, clear data', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(240_000);
    const { buildTestApp } = await import('../scripts/buildTestApp.mjs');
    const { apk } = buildTestApp();
    const apkPath = apk.replace(/\\/g, '/');

    const infoBefore = await ok('adb_get_app_info', { package: PKG });
    await ok('adb_uninstall', { package: PKG }, 60_000);
    const infoAfterUninstall = await tool('adb_get_app_info', { package: PKG });
    // dumpsys answers empty for an uninstalled package — the version line
    // present before must be gone afterwards, whichever success envelope
    // the tool reports for the degenerate case.
    const beforeText = JSON.stringify(infoBefore);
    const afterText = JSON.stringify(infoAfterUninstall);
    expect(beforeText).toMatch(/versionName|versionCode/);
    expect(afterText).not.toMatch(/versionName/);

    await ok('adb_install', { apkPath }, 120_000);
    await ok('ui_launch_app', { package: PKG }, 60_000);
    await ok('adb_clear_app_data', { package: PKG }, 60_000);
    await ok('ui_launch_app', { package: PKG }, 60_000);
  });

  test('hot reload: explicit, cached and bare calls reinstall truly', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(240_000);
    const { buildTestApp } = await import('../scripts/buildTestApp.mjs');
    const { apk } = buildTestApp();
    const apkPath = apk.replace(/\\/g, '/');

    const explicit = await tool('adb_hot_reload', { package: PKG, apkPath }, 120_000);
    expect(explicit.error ?? null, 'explicit hot reload error').toBeNull();
    expect(explicit.success, 'explicit hot reload').toBe(true);
    expect(explicit.installed).toBe(true);

    const cachedPath = await tool('adb_hot_reload', { package: PKG }, 120_000);
    expect(cachedPath.success, 'apkPath served from session cache').toBe(true);

    const bare = await tool('adb_hot_reload', {}, 120_000);
    expect(bare.error ?? null, 'bare hot reload error').toBeNull();
    expect(bare.success, 'package and path served from session caches').toBe(true);
  });

  test('wifi connect validation is honest; roundtrip when networking allows', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    test.setTimeout(180_000);

    // Deterministic negative validation — unroutable address must fail
    // honestly everywhere.
    const impossible = await client.callTool<ToolResult>(
      'adb_wifi_connect',
      { host: '192.0.2.1', port: 5555 },
      45_000,
    );
    expect(impossible.success).toBe(false);
    expect(String(impossible.error).length).toBeGreaterThan(0);

    // Positive attempt: enable adbd tcpip and connect through the device's
    // own address. Emulator NAT usually blocks inbound connects, so both
    // outcomes are acceptable — but a successful connect must be followed
    // by a clean disconnect, exercising the pair.
    try {
      adb(['-s', requireSerial(), 'tcpip', '5555'], 15_000);
      // tcpip restarts adbd — the transport goes offline for seconds. Wait
      // for it to come back instead of racing the restart.
      adb(['-s', requireSerial(), 'wait-for-device'], 30_000);
      const start2 = Date.now();
      for (;;) {
        try {
          if (adb(['-s', requireSerial(), 'shell', 'echo up'], 10_000).trim() === 'up') break;
        } catch {
          // transport not back yet
        }
        if (Date.now() - start2 > 20_000) break;
        // oxlint-disable-next-line no-await-in-loop -- intentional polling loop
        await new Promise((resolve) => setTimeout(resolve, 1_000));
      }
      const ipRoute = adb(
        ['-s', requireSerial(), 'shell', 'ip -f inet addr show'],
        15_000,
      );
      const match = /inet (10\.0\.2\.15|\d+\.\d+\.\d+\.\d+)\//.exec(ipRoute);
      if (match) {
        const connected = await client.callTool<ToolResult>(
          'adb_wifi_connect',
          { host: match[1], port: 5555 },
          45_000,
        );
        if (connected.success) {
          const disconnected = await client.callTool<ToolResult>('adb_wifi_disconnect', {
            host: match[1],
            port: 5555,
          });
          expect(disconnected.success).toBe(true);
        } else {
          expect(String(connected.error)).toMatch(/connect|refused|timeout|unreachable|host/i);
        }
      }
    } finally {
      try {
        adb(['usb'], 15_000);
      } catch {
        // the daemon may already be back on USB — fine
      }
      // Wait for the USB transport to reappear so nothing after this test
      // races a half-restarted adbd.
      const start = Date.now();
      for (;;) {
        try {
          const state = adb(['get-state'], 10_000);
          if (state.trim() === 'device') break;
        } catch {
          // adbd still restarting
        }
        if (Date.now() - start > 30_000) break;
        // oxlint-disable-next-line no-await-in-loop -- intentional polling loop
        await new Promise((resolve) => setTimeout(resolve, 1_000));
      }
    }
  });

  test('coverage: every advertised tool was exercised', async () => {
    test.skip(Boolean(skipReason), skipReason ?? '');
    // File-backed tracking — survives Playwright worker restarts that reset
    // in-memory module state mid-run.
    const exercised = readCoverage();
    const missing = advertisedTools.filter((name) => !exercised.has(name));
    expect(missing, `tools never invoked: ${missing.join(', ')}`).toEqual([]);
  });
});
