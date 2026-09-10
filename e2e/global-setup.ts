import { spawn } from 'node:child_process';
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

/// Poll the WebView2 CDP endpoint until /json/version answers.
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

async function globalSetup(): Promise<void> {
  cleanStateFiles();
  deleteDiscoveryFile();

  const cdpPort = await pickFreePort();
  const binary = findTauriBinary();
  // The Tauri app opens a WebView window by default (starts hidden in the
  // tray). ANDROID_MCP_E2E_CDP_PORT makes setup() build the main window with
  // --remote-debugging-port so Playwright can attach over CDP.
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
  await waitForCdp(cdpPort);
  fs.writeFileSync(pidFile, String(appProcess.pid));
  fs.writeFileSync(cdpFile, JSON.stringify({ port: cdpPort }));
  console.log(
    `[e2e] Tauri host ready (pid=${appProcess.pid}, port=${discovery.port}, cdp=${cdpPort}, instance=${discovery.instanceId})`,
  );
}

export default globalSetup;
