import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import { chromium, type Browser, type Page, type Route } from 'playwright';
import { getCdpPort } from './helpers.js';

/**
 * Non-Windows UI e2e transport.
 *
 * The real Tauri app exposes `ANDROID_MCP_E2E_CDP_PORT` as a newline-JSON TCP
 * bridge (`src-tauri/src/e2e_bridge.rs`) that mirrors the Tauri invoke/Channel
 * surface. This module launches a Playwright Chromium page, serves `ui/dist`
 * under the same `http://tauri.localhost` origin the real WebView uses, and
 * injects a `__TAURI_INTERNALS__` shim whose `invoke` is proxied through
 * `page.exposeFunction` to the app's bridge socket. Channel pushes (`{ch, seq,
 * data}`) are routed back into the page as `{index, message}` callbacks —
 * the same envelope `@tauri-apps/api` delivers inside a real WebView.
 */

const UI_DIST = path.resolve('ui', 'dist');

/// Subset of `window.__TAURI_INTERNALS__` the frontend touches: invoke +
/// callback registry for `Channel`, metadata for `getCurrentWindow()`, plus
/// `window.__TAURI__.event.emit` used by index.html's error forwarding.
/// `plugin:*` invokes (window hide, webview reload) resolve locally — they
/// have no meaning outside a real WebView.
const TAURI_SHIM = `(() => {
  const callbacks = new Map();
  let nextCbId = 1;
  window.__E2E_INVOCATIONS__ = [];
  window.__TAURI_INTERNALS__ = {
    transformCallback: (cb) => {
      const id = nextCbId++;
      callbacks.set(id, cb);
      return id;
    },
    unregisterCallback: (id) => callbacks.delete(id),
    runCallback: (id, data) => {
      const cb = callbacks.get(id);
      if (cb) cb(data);
    },
    invoke: (cmd, args) => {
      const argsJson = JSON.stringify(args ?? {});
      window.__E2E_INVOCATIONS__.push({ cmd, args: JSON.parse(argsJson), at: Date.now() });
      if (cmd.startsWith('plugin:')) return Promise.resolve(null);
      return window.__e2eInvoke(cmd, argsJson).then((r) => {
        if (r && typeof r === 'object' && 'err' in r) throw new Error(String(r.err));
        return r ? r.ok : r;
      });
    },
    convertFileSrc: (p) => p,
    metadata: {
      currentWindow: { label: 'main' },
      currentWebview: { label: 'main', windowLabel: 'main' },
      windows: [{ label: 'main' }],
      webviews: [{ label: 'main', windowLabel: 'main' }],
    },
    plugins: {},
  };
  // Pushed by the harness when a {ch, seq, data} frame arrives on the bridge.
  window.__e2eChannelDispatch = (chId, index, message) => {
    const cb = callbacks.get(Number(chId));
    if (cb) cb({ index, message });
  };
  window.__TAURI__ = {
    event: {
      emit: (event, payload) => {
        window.__E2E_INVOCATIONS__.push({ cmd: '__emit__', args: { event, payload }, at: Date.now() });
        return Promise.resolve();
      },
      listen: () => Promise.resolve(() => {}),
      once: () => Promise.resolve(() => {}),
    },
  };
})();`;

interface PendingInvoke {
  resolve: (value: unknown) => void;
  reject: (error: Error) => void;
}

/// Persistent TCP client for the in-app e2e bridge. Requests are correlated
/// by `id`; unsolicited `{ch, seq, data}` frames are fanned out to `onPush`
/// listeners (the browser page's channel dispatch).
export class UiBridgeClient {
  private readonly socket = new net.Socket();
  private buffer = '';
  private nextId = 1;
  private readonly pending = new Map<number, PendingInvoke>();
  private readonly pushListeners = new Set<(ch: string, seq: number, data: unknown) => void>();

  async connect(port: number, timeoutMs = 15_000): Promise<void> {
    this.socket.setEncoding('utf8');
    this.socket.on('data', (chunk: string) => this.onData(chunk));
    this.socket.on('error', () => {});
    this.socket.on('close', () => {
      for (const { reject } of this.pending.values()) {
        reject(new Error('e2e bridge connection closed'));
      }
      this.pending.clear();
    });

    const start = Date.now();
    for (;;) {
      try {
        // oxlint-disable-next-line no-await-in-loop -- intentional connect-retry polling
        await new Promise<void>((resolve, reject) => {
          this.socket.once('error', reject);
          this.socket.connect(port, '127.0.0.1', resolve);
        });
        return;
      } catch (error) {
        if (Date.now() - start > timeoutMs) {
          throw new Error(
            `e2e UI bridge on 127.0.0.1:${port} did not accept a connection within ${timeoutMs}ms`,
            { cause: error },
          );
        }
        // oxlint-disable-next-line no-await-in-loop -- intentional polling
        await new Promise((resolve) => setTimeout(resolve, 150));
      }
    }
  }

  invoke(cmd: string, args: unknown): Promise<unknown> {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.socket.write(`${JSON.stringify({ id, cmd, args })}\n`);
    });
  }

  onPush(listener: (ch: string, seq: number, data: unknown) => void): void {
    this.pushListeners.add(listener);
  }

  private onData(chunk: string): void {
    this.buffer += chunk;
    const lines = this.buffer.split('\n');
    this.buffer = lines.pop() ?? '';
    for (const line of lines) {
      const trimmed = line.trim();
      if (!trimmed) continue;
      let frame: Record<string, unknown>;
      try {
        frame = JSON.parse(trimmed) as Record<string, unknown>;
      } catch {
        continue;
      }
      if (typeof frame.ch === 'string') {
        for (const listener of this.pushListeners) {
          listener(frame.ch, frame.seq as number, frame.data);
        }
        continue;
      }
      const id = frame.id as number;
      const entry = this.pending.get(id);
      if (!entry) continue;
      this.pending.delete(id);
      if ('err' in frame) {
        entry.reject(new Error(String(frame.err)));
      } else {
        entry.resolve(frame.ok);
      }
    }
  }
}

const MIME_TYPES: Record<string, string> = {
  '.html': 'text/html',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.ico': 'image/x-icon',
  '.json': 'application/json',
  '.map': 'application/json',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2',
  '.ttf': 'font/ttf',
};

/// Serve `ui/dist` for requests to `http://tauri.localhost` — the same origin
/// the production WKWebView/WebView2 build uses. Everything else falls
/// through to the network (unused; the bundle is self-contained).
async function serveUiDist(route: Route): Promise<void> {
  const url = new URL(route.request().url());
  if (url.host !== 'tauri.localhost') {
    await route.continue();
    return;
  }
  let pathname = decodeURIComponent(url.pathname);
  if (pathname === '/') pathname = '/index.html';
  const file = path.join(UI_DIST, pathname);
  if (!file.startsWith(UI_DIST) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
    await route.fulfill({ status: 404, body: `not found: ${pathname}` });
    return;
  }
  await route.fulfill({
    path: file,
    contentType: MIME_TYPES[path.extname(file).toLowerCase()] ?? 'application/octet-stream',
  });
}

/**
 * Launch a Chromium page running the real `ui/dist` bundle, wired to the
 * Tauri app's e2e IPC bridge. Used on macOS/Linux where the WebView has no
 * CDP endpoint — the Windows path attaches to WebView2 instead (`connectUi`
 * in helpers.ts picks per-platform).
 */
export async function connectUiBrowser(
  timeoutMs = 30_000,
): Promise<{ browser: Browser; page: Page }> {
  const bridge = new UiBridgeClient();
  await bridge.connect(getCdpPort(), timeoutMs);

  const browser = await chromium.launch();
  // Match the desktop app's dark-theme detection (prefers-color-scheme) so
  // computed-style assertions exercise the JetBrains dark tokens.
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    colorScheme: 'dark',
  });
  const page = await context.newPage();

  await page.exposeFunction('__e2eInvoke', async (cmd: string, argsJson: string) => {
    try {
      return { ok: await bridge.invoke(cmd, JSON.parse(argsJson) as unknown) };
    } catch (error) {
      return { err: error instanceof Error ? error.message : String(error) };
    }
  });
  bridge.onPush((ch, seq, data) => {
    void page
      .evaluate(
        ([id, index, message]) => {
          const w = window as unknown as {
            __e2eChannelDispatch?: (c: number, i: number, m: unknown) => void;
          };
          if (w.__e2eChannelDispatch) {
            w.__e2eChannelDispatch(Number(id), index, message);
          }
        },
        [ch, seq, data] as const,
      )
      .catch(() => {});
  });

  await page.addInitScript(TAURI_SHIM);
  await page.route('**/*', serveUiDist);
  await page.goto('http://tauri.localhost/');
  return { browser, page };
}
