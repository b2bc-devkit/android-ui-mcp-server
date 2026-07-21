import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { cleanStateFiles, deleteDiscoveryFile, pidFile, waitForDiscovery } from './helpers.js';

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

async function globalSetup(): Promise<void> {
  cleanStateFiles();
  deleteDiscoveryFile();

  const binary = findTauriBinary();
  // The Tauri app opens a WebView window by default. On headless CI we want
  // to suppress the window — the MCP TCP listener runs regardless of the
  // window state. The `--headless` flag is respected by our Tauri app's
  // setup (it skips showing the main window).
  const appProcess = spawn(binary, [], {
    env: {
      ...process.env,
      RUST_LOG: 'warn',
    },
    stdio: 'pipe',
  });

  appProcess.on('error', (error) => {
    console.error('Failed to start Tauri app:', error);
  });

  const discovery = await waitForDiscovery(30_000);
  fs.writeFileSync(pidFile, String(appProcess.pid));
  console.log(
    `[e2e] Tauri host ready (pid=${appProcess.pid}, port=${discovery.port}, instance=${discovery.instanceId})`,
  );
}

export default globalSetup;
