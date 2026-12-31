import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import path from 'node:path';
import {
  cdpFile,
  cleanStateFiles,
  deleteDiscoveryFile,
  pidFile,
  waitForDiscovery,
} from './helpers.js';

function findTauriBinary(): string {
  const candidates = [
    path.resolve('target', 'release', 'android-ui-mcp-server'),
    path.resolve('target', 'release', 'android-ui-mcp-server.exe'),
    path.resolve('target', 'debug', 'android-ui-mcp-server'),
    path.resolve('target', 'debug', 'android-ui-mcp-server.exe'),
  ];
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) {
      return candidate;
    }
  }
  throw new Error(
    'android-ui-mcp-server (Tauri app) binary not found. Build it with `npm run build:tauri` first.',
  );
}

/// Reserve an ephemeral TCP port by binding 0 then closing.
function pickFreePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.once('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();
      const port = typeof address === 'object' && address ? address.port : 0;
      server.close(() => resolve(port));
    });
  });
}

/// Poll the WebView2 CDP endpoint until /json/version answers (Windows only).
function waitForCdp(port: number, timeoutMs = 30_000): Promise<void> {
  const start = Date.now();
  return new Promise((resolve, reject) => {
    const tick = () => {
      const request = http.get(
        { host: '127.0.0.1', port, path: '/json/version', timeout: 1000 },
        (res) => {
          res.resume();
          if (res.statusCode === 200) {
            resolve();
          } else {
            retry();
          }
        },
      );
      request.on('error', retry);
      request.on('timeout', () => {
        request.destroy();
        retry();
      });
    };
    const retry = () => {
      if (Date.now() - start > timeoutMs) {
        reject(new Error(`CDP endpoint on 127.0.0.1:${port} did not answer within ${timeoutMs}ms`));
        return;
      }
      setTimeout(tick, 250);
    };
    tick();
  });
}

/// Poll the app's e2e UI IPC bridge until it accepts a TCP connection
/// (macOS/Linux — see `e2e_bridge.rs` / `ui-bridge.ts`).
function waitForTcpBridge(port: number, timeoutMs = 30_000): Promise<void> {
  const start = Date.now();
  return new Promise((resolve, reject) => {
    const tick = () => {
      const socket = new net.Socket();
      socket.setTimeout(1000);
      socket.once('error', retry);
      socket.once('timeout', () => {
        socket.destroy();
        retry();
      });
      socket.connect(port, '127.0.0.1', () => {
        socket.destroy();
        resolve();
      });
    };
    const retry = () => {
      if (Date.now() - start > timeoutMs) {
        reject(
          new Error(`e2e UI bridge on 127.0.0.1:${port} did not answer within ${timeoutMs}ms`),
        );
        return;
      }
      setTimeout(tick, 250);
    };
    tick();
  });
}

/// Terminate any pre-existing host instances. The app is a singleton: when
/// one is already running, a freshly spawned instance forwards its
/// activation and exits — so the discovery file would never appear and the
/// suite would time out. Owning the host lifecycle is the suite's design
/// point (zz-shutdown terminates it at the end); a killed interactive host
/// is harmlessly respawned by the MCP proxy on the next tool call.
function killPreExistingInstances(): void {
  const isWindows = process.platform === 'win32';
  for (const name of ['android-ui-mcp-server', 'android-mcp-proxy']) {
    const image = isWindows ? `${name}.exe` : name;
    try {
      if (isWindows) {
        execFileSync('taskkill', ['/IM', image, '/F'], {
          stdio: ['ignore', 'ignore', 'ignore'],
        });
      } else {
        execFileSync('pkill', ['-f', `${name}([[:space:]]|$)`], {
          stdio: ['ignore', 'ignore', 'ignore'],
        });
      }
    } catch {
      // Nothing running — the desired state either way.
    }
  }
}

async function globalSetup(): Promise<void> {
  killPreExistingInstances();
  cleanStateFiles();
  deleteDiscoveryFile();

  const cdpPort = await pickFreePort();
  const binary = findTauriBinary();
  // ANDROID_MCP_E2E_CDP_PORT selects the e2e remote-control transport:
  // Windows (WebView2) — the main window is created with CDP remote
  // debugging; macOS/Linux (WKWebView/WebKitGTK) — no window is created and
  // the same IPC surface is exposed over a TCP bridge socket instead.
  const appProcess = spawn(binary, [], {
    env: {
      ...process.env,
      RUST_LOG: 'warn',
      ANDROID_MCP_E2E_CDP_PORT: String(cdpPort),
    },
    stdio: 'pipe',
  });

  appProcess.on('error', (error) => {
    console.error('Failed to start Tauri app:', error);
  });

  const discovery = await waitForDiscovery(30_000);
  if (process.platform === 'win32') {
    await waitForCdp(cdpPort);
  } else {
    await waitForTcpBridge(cdpPort);
  }
  fs.writeFileSync(pidFile, String(appProcess.pid));
  fs.writeFileSync(cdpFile, JSON.stringify({ port: cdpPort }));
  console.log(
    `[e2e] Tauri host ready (pid=${appProcess.pid}, port=${discovery.port}, e2e=${cdpPort} ${process.platform === 'win32' ? 'cdp' : 'bridge'}, instance=${discovery.instanceId})`,
  );
}

export default globalSetup;
