/**
 * Electron main process for the Android UI MCP Server admin dashboard.
 *
 * This is a thin UI shell — the MCP server (Node.js) runs as a separate
 * process and serves the admin UI over HTTP on a random localhost port.
 * The server writes that port to a temp file (`android-ui-mcp-server.dashboard-port`)
 * which this Electron process reads to know which URL to load.
 *
 * Lifecycle:
 * 1. AI agent (or user) starts the MCP server (`node dist/index.js`)
 * 2. Server binds an HTTP port, writes it to the port file
 * 3. Server spawns this Electron process (`electron electron/main.cjs`)
 * 4. Electron reads the port file, creates a BrowserWindow, loads the URL
 * 5. When the window is closed, Electron exits (the server keeps running)
 */

// ── ELECTRON_RUN_AS_NODE guard ─────────────────────────────────────────────
// See electron/launcher.cjs for full explanation. In short: if the env var
// is set (e.g. launched from an IDE terminal), Electron runs as plain Node.js
// with no GUI. Re-spawn without the env var and exit.
if (process.env.ELECTRON_RUN_AS_NODE) {
  const { spawn: _spawn } = require('node:child_process');
  const _env = { ...process.env };
  _env.ELECTRON_RUN_AS_NODE = undefined;
  const _args = process.argv.slice(2);
  const _child = _spawn(process.execPath, _args, {
    detached: true,
    stdio: 'ignore',
    env: _env,
    windowsHide: false,
  });
  _child.unref();
  _child.on('error', () => {});
  process.exit(0);
}
// ────────────────────────────────────────────────────────────────────────────

const { app, BrowserWindow, shell } = require('electron');
const { readFileSync, existsSync } = require('node:fs');
const { join } = require('node:path');
const { tmpdir } = require('node:os');
const net = require('node:net');

const PORT_FILE = join(tmpdir(), 'android-ui-mcp-server.dashboard-port');
const ICON_PATH = join(process.cwd(), 'assets', 'icons', 'android-ui-mcp-server-256.png');

/**
 * Read the dashboard port from the temp file written by the MCP server.
 * Returns 0 if the file doesn't exist or is invalid.
 */
function readDashboardPort() {
  try {
    if (!existsSync(PORT_FILE)) return 0;
    const raw = readFileSync(PORT_FILE, 'utf8').trim();
    const port = Number.parseInt(raw, 10);
    return Number.isFinite(port) && port > 0 ? port : 0;
  } catch {
    return 0;
  }
}

/**
 * Probe whether a TCP port on 127.0.0.1 is currently accepting connections.
 * Guards against using a stale port file from a previous server instance.
 */
function isPortReachable(port, timeoutMs = 500) {
  return new Promise((resolve) => {
    const socket = new net.Socket();
    let settled = false;
    const done = (result) => {
      if (settled) return;
      settled = true;
      socket.destroy();
      resolve(result);
    };
    socket.setTimeout(timeoutMs);
    socket.once('connect', () => done(true));
    socket.once('timeout', () => done(false));
    socket.once('error', () => done(false));
    socket.connect(port, '127.0.0.1');
  });
}

/**
 * Wait for the port file to appear (server may not have written it yet) AND
 * verify the port is actually live. Polls every 200ms up to 10 seconds.
 */
async function waitForPortFile(timeoutMs = 10000) {
  const intervalMs = 200;
  const deadline = Date.now() + timeoutMs;
  let lastPort = 0;
  while (Date.now() < deadline) {
    const port = readDashboardPort();
    if (port > 0 && port !== lastPort) {
      lastPort = port;
      // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
      const reachable = await isPortReachable(port);
      if (reachable) return port;
    }
    await new Promise((resolve) => setTimeout(resolve, intervalMs));
  }
  return 0;
}

/** @type {BrowserWindow | null} */
let mainWindow = null;

async function createWindow() {
  const port = await waitForPortFile();
  if (port === 0) {
    console.error('[Electron] Could not determine dashboard port from port file. Exiting.');
    app.quit();
    return;
  }

  const dashboardUrl = `http://127.0.0.1:${port}/`;
  console.log(`[Electron] Loading dashboard: ${dashboardUrl}`);

  mainWindow = new BrowserWindow({
    width: 1400,
    height: 900,
    minWidth: 1024,
    minHeight: 600,
    title: 'Android UI MCP Server',
    icon: ICON_PATH,
    autoHideMenuBar: true,
    webPreferences: {
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  });

  // Open external links in the system browser, not inside Electron
  mainWindow.webContents.setWindowOpenHandler(({ url }) => {
    if (url.startsWith('http://') || url.startsWith('https://')) {
      shell.openExternal(url);
    }
    return { action: 'deny' };
  });

  mainWindow.loadURL(dashboardUrl);

  mainWindow.on('closed', () => {
    mainWindow = null;
  });
}

app.whenReady().then(createWindow);

app.on('window-all-closed', () => {
  app.quit();
});

app.on('activate', () => {
  if (mainWindow === null) {
    void createWindow();
  }
});
