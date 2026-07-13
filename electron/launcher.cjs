// ── ELECTRON_RUN_AS_NODE guard ─────────────────────────────────────────────
// When the Electron binary is launched from an environment that has
// ELECTRON_RUN_AS_NODE=1 set (e.g. an IDE integrated terminal where the MCP
// server was configured with that env var, or the NSIS installer inherited it
// from the parent process), Electron starts in plain Node.js mode — no GUI,
// no BrowserWindow, app.whenReady() never fires, and the process exits silently
// ("nothing happens" from the user's perspective).
//
// This env var is checked by the Electron binary at process startup, before
// any JavaScript runs, so we cannot simply delete it from process.env and
// continue. Instead, we detect the situation here, re-spawn the same binary
// without the env var (so the child starts in full GUI mode), and exit.
//
// IMPORTANT: `delete _env.ELECTRON_RUN_AS_NODE` must be used — NOT
// `_env.ELECTRON_RUN_AS_NODE = undefined`. Setting to `undefined` leaves the
// key in the object, and Node.js' child_process.spawn serialises it as the
// string "undefined" (truthy), causing an infinite respawn loop.
if (process.env.ELECTRON_RUN_AS_NODE) {
  const { spawn: _spawn } = require('node:child_process');
  // IMPORTANT: We must REMOVE ELECTRON_RUN_AS_NODE from the env, not set it to
  // undefined. `= undefined` leaves the key in the object, and child_process
  // serialises it as the string "undefined" (truthy), causing an infinite
  // respawn loop. Destructuring with rest creates a new object without the key.
  const { ELECTRON_RUN_AS_NODE: _removed, ..._env } = process.env;
  void _removed;
  // In Node.js mode, argv = [execPath, scriptPath, ...extraArgs].
  // In GUI mode, Electron loads the main script from package.json's "main"
  // field automatically, so we only forward extraArgs (skip execPath + script).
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

const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const net = require('node:net');
const { spawn } = require('node:child_process');
const { app, BrowserWindow, Menu, shell } = require('electron');

const APP_ASAR_RE = /app\.asar(?!\.unpacked)/;

// How long to wait for the MCP server to write its dashboard port file.
// A freshly installed app can take 30-60s to cold-start on Windows (antivirus
// scans every unpacked node_modules file on first read), so this must be
// generous — the user sees a loading screen in the meantime.
const SERVER_START_TIMEOUT_MS = 120000;

let serverChild = null;
let dashboardWindow = null;

// ── Single-instance lock ───────────────────────────────────────────────────
// The MCP server is configured in multiple AI clients (Claude Code, Windsurf,
// Devin, etc.). Each client spawns its own MCP server instance, and each
// instance calls launchElectronUI() which spawns the Electron binary. Without
// a single-instance lock, every spawn creates a new BrowserWindow — the user
// sees N duplicate dashboard windows (one per running MCP server instance).
//
// With the lock, only the FIRST Electron process gets a window. Subsequent
// spawns fail to acquire the lock, trigger the 'second-instance' event on the
// first process (which focuses the existing window), and quit immediately.
const gotTheLock = app.requestSingleInstanceLock();
if (!gotTheLock) {
  // Another instance already has the lock — exit silently.
  // The first instance will focus its window via the 'second-instance' handler.
  app.quit();
} else {
  app.on('second-instance', () => {
    // A second Electron process tried to start — focus our existing window.
    if (dashboardWindow && !dashboardWindow.isDestroyed()) {
      if (dashboardWindow.isMinimized()) {
        dashboardWindow.restore();
      }
      dashboardWindow.show();
      dashboardWindow.focus();
    }
  });
}
// ────────────────────────────────────────────────────────────────────────────

function resolvePackagedAppPath(...segments) {
  return path.resolve(__dirname, ...segments);
}

function resolveUnpackedAppPath(...segments) {
  const baseDir = __dirname.includes('app.asar')
    ? __dirname.replace(APP_ASAR_RE, 'app.asar.unpacked')
    : __dirname;
  return path.resolve(baseDir, ...segments);
}

function getServerEntryPath() {
  return resolveUnpackedAppPath('..', 'dist', 'index.js');
}

function getIconPath() {
  if (process.platform === 'win32') {
    return resolvePackagedAppPath('..', 'assets', 'icons', 'android-ui-mcp-server.ico');
  }
  if (process.platform === 'darwin') {
    return resolvePackagedAppPath('..', 'assets', 'icons', 'android-ui-mcp-server.icns');
  }
  return resolvePackagedAppPath('..', 'assets', 'icons', 'android-ui-mcp-server-512.png');
}

function getPortFilePath() {
  return path.join(os.tmpdir(), 'android-ui-mcp-server.dashboard-port');
}

/**
 * Delete the stale dashboard-port temp file so that waitForPortFile() doesn't
 * pick up a port from a previous server instance. On relaunch (2nd launch),
 * the old port file would still be present and waitForPortFile would read it
 * immediately — before the new server has written its own port — causing the
 * dashboard to load a dead URL (blank window).
 */
function deleteStalePortFile() {
  try {
    fs.unlinkSync(getPortFilePath());
  } catch {
    // ignore — file may not exist
  }
}

/**
 * Probe whether a TCP port on 127.0.0.1 is currently accepting connections.
 * Used to verify the port from the file actually belongs to a live server
 * (guards against a stale file written between unlink and server start).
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

function spawnServer() {
  if (serverChild) {
    return serverChild;
  }

  const serverEntry = getServerEntryPath();
  serverChild = spawn(process.execPath, [serverEntry], {
    env: {
      ...process.env,
      ELECTRON_RUN_AS_NODE: '1',
      ANDROID_MCP_DISABLE_AUTO_UI: '1',
    },
    stdio: 'ignore',
    windowsHide: true,
  });
  serverChild.unref();
  serverChild.on('exit', () => {
    serverChild = null;
  });
  return serverChild;
}

function wait(ms) {
  return new Promise((resolve) => {
    setTimeout(resolve, ms);
  });
}

/**
 * Wait for the dashboard port file to appear AND verify the port is actually
 * accepting connections. This prevents loading a stale port from a previous
 * server instance (blank dashboard on relaunch).
 */
async function waitForPortFile(timeoutMs = SERVER_START_TIMEOUT_MS) {
  const portFile = getPortFilePath();
  const deadline = Date.now() + timeoutMs;
  let lastPort = 0;
  while (Date.now() < deadline) {
    try {
      const raw = fs.readFileSync(portFile, 'utf8').trim();
      const port = Number.parseInt(raw, 10);
      if (Number.isInteger(port) && port > 0 && port !== lastPort) {
        lastPort = port;
        // Verify the port is actually live before using it
        // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
        const reachable = await isPortReachable(port);
        if (reachable) {
          return port;
        }
      }
    } catch {
      // retry
    }
    await wait(250);
  }
  throw new Error(`Timed out waiting for dashboard port file: ${portFile}`);
}

function attachExternalLinkHandlers(window) {
  window.webContents.setWindowOpenHandler(({ url }) => {
    shell.openExternal(url).catch(() => {});
    return { action: 'deny' };
  });
  window.webContents.on('will-navigate', (event, url) => {
    if (!url.startsWith('http://127.0.0.1:') && !url.startsWith('http://localhost:')) {
      event.preventDefault();
      shell.openExternal(url).catch(() => {});
    }
  });
}

function buildWindowOptions() {
  return {
    width: 1200,
    height: 860,
    backgroundColor: '#0b1220',
    autoHideMenuBar: true,
    show: false,
    icon: getIconPath(),
    webPreferences: {
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: false,
    },
  };
}

function focusWindow(window) {
  if (!window || window.isDestroyed()) {
    return;
  }
  if (window.isMinimized()) {
    window.restore();
  }
  window.show();
  window.focus();
}

/**
 * Build a data: URL for a minimal static page shown inside the dashboard
 * window while the MCP server is starting (or after it failed to start).
 * Styled to match the dashboard's dark theme (#0b1220 background).
 */
function staticPageUrl({ title, message, spinner }) {
  const spinnerHtml = spinner
    ? '<div style="width:42px;height:42px;border:4px solid #1e293b;border-top-color:#38bdf8;border-radius:50%;animation:spin 1s linear infinite;margin:0 auto 24px"></div><style>@keyframes spin{to{transform:rotate(360deg)}}</style>'
    : '';
  const html = `<!doctype html><html><head><meta charset="utf-8"><title>${title}</title></head>
<body style="margin:0;background:#0b1220;color:#e2e8f0;font-family:'Segoe UI',system-ui,sans-serif;display:flex;align-items:center;justify-content:center;height:100vh">
<div style="text-align:center;max-width:520px;padding:24px">${spinnerHtml}
<h2 style="margin:0 0 12px;font-weight:600">${title}</h2>
<p style="margin:0;color:#94a3b8;line-height:1.6">${message}</p></div></body></html>`;
  return `data:text/html;charset=utf-8,${encodeURIComponent(html)}`;
}

async function openDashboardWindow() {
  if (dashboardWindow && !dashboardWindow.isDestroyed()) {
    focusWindow(dashboardWindow);
    return dashboardWindow;
  }

  // Create and show the window IMMEDIATELY with a loading screen. Previously
  // the window was only created after waitForPortFile() resolved — if the
  // server was slow to start (cold start + antivirus scan can take 30-60s on
  // a fresh install), the 15s timeout fired first and the app quit silently,
  // so clicking the shortcut appeared to do nothing.
  dashboardWindow = new BrowserWindow(buildWindowOptions());
  attachExternalLinkHandlers(dashboardWindow);
  dashboardWindow.once('ready-to-show', () => focusWindow(dashboardWindow));
  dashboardWindow.on('closed', () => {
    dashboardWindow = null;
  });
  dashboardWindow.loadURL(
    staticPageUrl({
      title: 'Android UI MCP Server',
      message:
        'Starting the MCP server\u2026 The first launch after installation may take a minute.',
      spinner: true,
    }),
  );

  try {
    const port = await waitForPortFile();
    if (dashboardWindow && !dashboardWindow.isDestroyed()) {
      dashboardWindow.loadURL(`http://127.0.0.1:${port}/`);
    }
  } catch (error) {
    console.error('[Launcher] Server did not start:', error);
    if (dashboardWindow && !dashboardWindow.isDestroyed()) {
      dashboardWindow.loadURL(
        staticPageUrl({
          title: 'The MCP server did not start',
          message:
            'Timed out waiting for the server to report its dashboard port. Close this window and try launching Android UI MCP Server again.',
          spinner: false,
        }),
      );
    }
  }
  return dashboardWindow;
}

function installMenu() {
  // Minimal app menu: no standalone wizard window. The setup flow is
  // available only through the built-in "Setup Android MCP Server" section
  // inside the dashboard.
  const template = [
    {
      label: app.name,
      submenu: [{ role: 'quit' }],
    },
  ];
  Menu.setApplicationMenu(Menu.buildFromTemplate(template));
}

async function bootstrap() {
  // When the server is already running (launched by an AI agent via stdio),
  // it spawns Electron with ANDROID_MCP_SERVER_RUNNING=1 to tell us "don't
  // spawn another server, just open the dashboard window". This prevents an
  // infinite loop: server → Electron → server → Electron → ...
  const serverAlreadyRunning = process.env.ANDROID_MCP_SERVER_RUNNING === '1';

  if (serverAlreadyRunning) {
    console.log('[Launcher] bootstrap: server already running, skipping server spawn');
  } else {
    console.log('[Launcher] bootstrap: deleting stale port file');
    deleteStalePortFile();
    console.log('[Launcher] bootstrap: spawning server');
    spawnServer();
  }
  console.log('[Launcher] bootstrap: installing menu');
  installMenu();
  console.log('[Launcher] bootstrap: opening dashboard window');
  await openDashboardWindow();
}

app.whenReady().then(() => {
  console.log('[Launcher] app ready, starting bootstrap...');
  bootstrap().catch((error) => {
    console.error('[Launcher] Bootstrap failed:', error);
    app.quit();
  });
});

function shutdown() {
  // Only kill the server if we spawned it. If the server was already running
  // (launched by an AI agent), closing the window should NOT kill the server.
  if (serverChild && !serverChild.killed) {
    serverChild.kill();
  }
  serverChild = null;
}

app.on('before-quit', shutdown);
app.on('window-all-closed', () => {
  shutdown();
  app.quit();
});
