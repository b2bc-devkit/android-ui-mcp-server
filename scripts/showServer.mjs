#!/usr/bin/env node

/**
 * "MCP: Show Server" task.
 *
 * If the Android UI MCP Server is already running, opens a browser tab on
 * its admin dashboard (discovered via the port file the server writes on
 * startup - see DASHBOARD_PORT_FILE in src/index.ts, since the dashboard
 * binds to an OS-assigned random port each run). If it's NOT running, does
 * exactly what "MCP: Start server" does (node dist/index.js, building first
 * if needed) - which itself opens the browser on its own dashboard as part
 * of its normal startup sequence.
 */

import { spawn, spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, '..');
const DASHBOARD_PORT_FILE = path.join(os.tmpdir(), 'android-ui-mcp-server.dashboard-port');

function isWindows() {
  return process.platform === 'win32';
}

function log(message) {
  console.log(`[show-server] ${message}`);
}

async function openUrlInBrowser(url) {
  if (isWindows()) {
    spawn('cmd', ['/c', 'start', '', url], {
      detached: true,
      stdio: 'ignore',
      windowsHide: true,
    }).unref();
    return;
  }
  if (process.platform === 'darwin') {
    spawn('open', [url], { detached: true, stdio: 'ignore' }).unref();
    return;
  }
  spawn('xdg-open', [url], { detached: true, stdio: 'ignore' }).unref();
}

async function findRunningDashboardUrl() {
  if (!existsSync(DASHBOARD_PORT_FILE)) return null;

  const port = Number(readFileSync(DASHBOARD_PORT_FILE, 'utf8').trim());
  if (!Number.isInteger(port) || port < 1 || port > 65535) return null;

  const url = `http://127.0.0.1:${port}/`;
  try {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 2000);
    const response = await fetch(`http://127.0.0.1:${port}/status`, { signal: controller.signal });
    clearTimeout(timer);
    return response.ok ? url : null;
  } catch {
    return null;
  }
}

function startServer() {
  log('No running server dashboard found; starting the server (same as "MCP: Start server")...');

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
      console.error('[show-server] npm run build failed; cannot start the MCP server.');
      process.exit(buildResult.status ?? 1);
    }
  }

  // Foreground, exactly like "MCP: Start server" (node dist/index.js) - the
  // server opens its own dashboard in the browser as part of its normal
  // startup sequence, so nothing further is needed here.
  const result = spawnSync(process.execPath, [distEntry], {
    cwd: PROJECT_ROOT,
    stdio: 'inherit',
    windowsHide: true,
  });
  process.exit(result.status ?? 0);
}

async function main() {
  const runningUrl = await findRunningDashboardUrl();
  if (runningUrl) {
    log(`Server already running; opening dashboard: ${runningUrl}`);
    await openUrlInBrowser(runningUrl);
    return;
  }

  startServer();
}

main().catch((error) => {
  console.error(`[show-server] Fatal error: ${error.message || error}`);
  process.exit(1);
});
