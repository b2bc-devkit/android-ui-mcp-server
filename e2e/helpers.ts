import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import { expect } from '@playwright/test';
import { chromium, type Browser, type Page } from 'playwright';

/// Discovery file published by the Tauri host (`android-mcp-host.json`) —
/// contains `{ protocolVersion, pid, port, instanceId, token }`.
const DISCOVERY_FILE_NAME = 'android-mcp-host.json';

export const discoveryFile = path.resolve('e2e', '.discovery.json');
export const pidFile = path.resolve('e2e', '.server-pid');
export const cdpFile = path.resolve('e2e', '.cdp.json');

/// Per-user app-data directory where the Tauri host writes the discovery
/// file. Must match `discovery_dir()` in `crates/mcp-server/src/daemon.rs`.
function discoveryDir(): string {
  if (process.platform === 'win32') {
    return path.join(process.env.LOCALAPPDATA ?? '', 'AndroidMCPServer');
  }
  if (process.platform === 'darwin') {
    return path.join(process.env.HOME ?? '', 'Library', 'Application Support', 'AndroidMCPServer');
  }
  return path.join(
    process.env.XDG_CONFIG_HOME ?? path.join(process.env.HOME ?? '', '.config'),
    'android-mcp-server',
  );
}

export function discoveryFilePath(): string {
  return path.join(discoveryDir(), DISCOVERY_FILE_NAME);
}

export interface HostDiscovery {
  protocolVersion: number;
  pid: number;
  port: number;
  instanceId: string;
  token: string;
}

function readDiscoverySync(): HostDiscovery | null {
  const file = discoveryFilePath();
  if (!fs.existsSync(file)) return null;
  try {
    const content = fs.readFileSync(file, 'utf8').trim();
    return JSON.parse(content) as HostDiscovery;
  } catch {
    return null;
  }
}

export function waitForDiscovery(timeoutMs = 30_000): Promise<HostDiscovery> {
  const start = Date.now();
  return new Promise((resolve, reject) => {
    const tick = () => {
      const discovery = readDiscoverySync();
      if (discovery) {
        // Cache to e2e/.discovery.json for teardown.
        fs.writeFileSync(discoveryFile, JSON.stringify(discovery));
        resolve(discovery);
        return;
      }
      if (Date.now() - start > timeoutMs) {
        reject(
          new Error(`Discovery file ${discoveryFilePath()} was not written within ${timeoutMs}ms`),
        );
        return;
      }
      setTimeout(tick, 100);
    };
    tick();
  });
}

export function deleteDiscoveryFile(): void {
  const file = discoveryFilePath();
  if (fs.existsSync(file)) {
    fs.unlinkSync(file);
  }
}

export function getDiscovery(): HostDiscovery {
  if (fs.existsSync(discoveryFile)) {
    return JSON.parse(fs.readFileSync(discoveryFile, 'utf8')) as HostDiscovery;
  }
  throw new Error('Discovery file not found — global setup did not run.');
}

export function cleanStateFiles(): void {
  for (const file of [discoveryFile, pidFile, cdpFile]) {
    if (fs.existsSync(file)) {
      fs.unlinkSync(file);
    }
  }
}

/// E2E remote-control port the app was launched with
/// (ANDROID_MCP_E2E_CDP_PORT). On Windows it is the WebView2 CDP port; on
/// macOS/Linux it is the app's UI IPC bridge port (`e2e_bridge.rs`).
/// Written by global-setup to `e2e/.cdp.json`.
export function getCdpPort(): number {
  if (fs.existsSync(cdpFile)) {
    return (JSON.parse(fs.readFileSync(cdpFile, 'utf8')) as { port: number }).port;
  }
  throw new Error('CDP port file not found — global setup did not run.');
}

/// Connects to the dashboard page for UI assertions. The transport is
/// platform-dependent:
/// - Windows: Playwright attaches to the app's WebView2 over CDP and returns
///   the live `http://tauri.localhost` page. Do not `browser.close()` — for
///   CDP-attached browsers that can tear down the webview; the connection
///   drops when the worker exits and teardown kills the app anyway.
/// - macOS/Linux: WKWebView/WebKitGTK have no CDP, so a Chromium page is
///   launched, `ui/dist` is served under `http://tauri.localhost`, and
///   `__TAURI_INTERNALS__.invoke` is proxied to the app's e2e TCP bridge
///   (`e2e/ui-bridge.ts`).
export async function connectUi(timeoutMs = 30_000): Promise<{ browser: Browser; page: Page }> {
  if (process.platform !== 'win32') {
    const { connectUiBrowser } = await import('./ui-bridge.js');
    return connectUiBrowser(timeoutMs);
  }
  const port = getCdpPort();
  const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
  const start = Date.now();
  for (;;) {
    for (const context of browser.contexts()) {
      for (const page of context.pages()) {
        if (page.url().startsWith('http://tauri.localhost')) {
          return { browser, page };
        }
      }
    }
    if (Date.now() - start > timeoutMs) {
      throw new Error('No tauri.localhost page appeared over CDP within timeout');
    }
    // oxlint-disable-next-line no-await-in-loop -- intentional polling loop
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
}

/// Closes the browser returned by {@link connectUi}. On Windows the browser
/// is CDP-attached to the app's real WebView2 — closing it could tear down
/// the webview, so this is a no-op there. On macOS/Linux each call launched
/// a standalone Chromium that must be closed, otherwise leaked instances
/// accumulate across the suite and starve later tests.
export async function closeUi(browser: Browser): Promise<void> {
  if (process.platform === 'win32') return;
  await browser.close();
}

/// Force English and the dark colour scheme, then reload so `detectLocale()`
/// / `detectTheme()` pick them up on mount. The overrides are `configurable`
/// because on Windows every test re-attaches to the same long-lived WebView2
/// page, so init scripts from earlier tests have already defined them.
export async function ensureEnglish(page: Page): Promise<void> {
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'languages', {
      get: () => ['en-US', 'en'],
      configurable: true,
    });
    Object.defineProperty(navigator, 'language', { get: () => 'en-US', configurable: true });
  });
  await page.reload();
  await page.waitForSelector('.section-card:visible', { timeout: 15_000 });
}

/// Drop the persisted dock layout (`useDockLayout` localStorage keys) and
/// reload so the page mounts with the default layout. On Windows every test
/// re-attaches to the same long-lived WebView2 page whose localStorage also
/// survives app restarts, so dock moves from one test would otherwise leak
/// into the next.
export async function resetDockLayout(page: Page): Promise<void> {
  await page.evaluate(() => {
    window.localStorage.removeItem('dockLayout.v1');
    window.localStorage.removeItem('dockCollapsedZones.v1');
    window.localStorage.removeItem('dockLayout.v2');
    window.localStorage.removeItem('dockCollapsedColumns.v1');
    window.localStorage.removeItem('dockActiveTabs.v1');
  });
  await page.reload();
  await page.waitForSelector('.section-card:visible', { timeout: 15_000 });
}

/// Make a docked section the visible tab of its corner panel. Every panel
/// zone shows exactly one section at a time; the rest stay mounted but
/// hidden. Clicking the section's edge-strip icon activates its tab (and
/// restores a collapsed column). Safe to call when the section is already
/// visible — it returns without clicking, so it never collapses a column by
/// re-clicking the active tab.
export async function showDockSection(page: Page, id: string): Promise<void> {
  const card = page.locator(`.section-card[data-section-id="${id}"]`);
  if (await card.isVisible()) return;
  // Bounded action timeout — an unbounded wait here would burn the whole
  // test timeout before the caller's assertion names the failing section.
  await page.locator(`[data-testid="dock-strip-${id}"]`).click({ timeout: 10_000 });
  await expect(card).toBeVisible({ timeout: 5_000 });
  // Move off the strip icon — its tooltip stays open while hovered and can
  // overlay the panel's card header, intercepting the next click.
  const vp = page.viewportSize();
  await page.mouse.move((vp?.width ?? 800) / 2, (vp?.height ?? 600) / 2);
}

/// `window.__E2E_INVOCATIONS__` is written by the browser-side Tauri shim in
/// `ui-bridge.ts`. On Windows the page runs inside the real WebView2 with
/// native IPC, so no journal exists and IPC-dispatch assertions must be
/// skipped there.
export const ipcJournalAvailable = process.platform !== 'win32';

export interface McpRequest {
  jsonrpc: '2.0';
  id: number;
  method: string;
  params?: Record<string, unknown>;
}

/// Connect to the Tauri host's authenticated MCP TCP listener, perform the
/// proxy handshake (type/token/instanceId), then send JSON-RPC requests and
/// collect responses. The handshake mirrors `android-mcp-proxy`'s
/// `authenticate()` so we exercise the same code path the real proxy uses.
/// `discovery` defaults to the cached discovery from global-setup.
export function mcpCall(
  requests: McpRequest[],
  discovery: HostDiscovery = getDiscovery(),
): Promise<Record<string, unknown>[]> {
  return new Promise((resolve, reject) => {
    const socket = new net.Socket();
    let buffer = '';
    const responses: Record<string, unknown>[] = [];
    let handshakeComplete = false;

    socket.setTimeout(15_000);
    socket.setEncoding('utf8');

    socket.on('error', reject);
    socket.on('timeout', () => {
      socket.destroy();
      reject(new Error('MCP TCP request timed out'));
    });

    socket.connect(discovery.port, '127.0.0.1', () => {
      // Send the authenticated proxy handshake — same format as
      // `android-mcp-proxy` sends.
      const hello = {
        type: 'android-mcp-proxy',
        protocolVersion: discovery.protocolVersion,
        pid: discovery.pid,
        instanceId: discovery.instanceId,
        token: discovery.token,
      };
      socket.write(`${JSON.stringify(hello)}\n`);
    });

    socket.on('data', (chunk: string) => {
      buffer += chunk;
      const lines = buffer.split('\n');
      buffer = lines.pop() ?? '';

      for (const line of lines) {
        const trimmed = line.trim();
        if (!trimmed) continue;
        try {
          const parsed = JSON.parse(trimmed) as Record<string, unknown>;
          if (!handshakeComplete) {
            // First message is the host's handshake reply.
            if (parsed.ok !== true || parsed.protocolVersion !== discovery.protocolVersion) {
              socket.destroy();
              reject(new Error(`MCP handshake rejected: ${trimmed}`));
              return;
            }
            handshakeComplete = true;
            // Now send the JSON-RPC requests.
            for (const request of requests) {
              socket.write(`${JSON.stringify(request)}\n`);
            }
            continue;
          }
          responses.push(parsed);
          if (responses.length === requests.length) {
            socket.end();
            resolve(responses);
            return;
          }
        } catch {
          // Ignore non-JSON chunks.
        }
      }
    });

    socket.on('close', () => {
      if (responses.length !== requests.length) {
        reject(
          new Error(
            `MCP TCP connection closed before all responses were received (got ${responses.length}/${requests.length})`,
          ),
        );
      }
    });
  });
}
