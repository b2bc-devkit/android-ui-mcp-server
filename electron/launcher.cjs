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
const { pathToFileURL } = require('node:url');
const { app, BrowserWindow, Menu, shell, ipcMain } = require('electron');

const APP_ASAR_RE = /app\.asar(?!\.unpacked)/;

let serverChild = null;
let dashboardWindow = null;
let wizardWindow = null;
let setupModulePromise = null;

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

function getSetupEntryPath() {
  return resolveUnpackedAppPath('..', 'dist', 'setup', 'index.js');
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

async function readSetupModule() {
  if (!setupModulePromise) {
    setupModulePromise = import(pathToFileURL(getSetupEntryPath()).href);
  }
  return setupModulePromise;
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
async function waitForPortFile(timeoutMs = 15000) {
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

async function openDashboardWindow() {
  if (dashboardWindow && !dashboardWindow.isDestroyed()) {
    focusWindow(dashboardWindow);
    return dashboardWindow;
  }

  const port = await waitForPortFile();
  dashboardWindow = new BrowserWindow(buildWindowOptions());
  attachExternalLinkHandlers(dashboardWindow);
  dashboardWindow.loadURL(`http://127.0.0.1:${port}/`);
  dashboardWindow.once('ready-to-show', () => focusWindow(dashboardWindow));
  dashboardWindow.on('closed', () => {
    dashboardWindow = null;
  });
  return dashboardWindow;
}

async function openWizardWindow() {
  if (wizardWindow && !wizardWindow.isDestroyed()) {
    focusWindow(wizardWindow);
    return wizardWindow;
  }

  // Mark setup as shown so the wizard only appears once per user profile.
  // The actual MCP configuration is applied separately via the wizard buttons
  // or the new "Setup Android MCP Server" section in the main dashboard.
  const markerPath = path.join(app.getPath('userData'), '.mcp-setup-done');
  try {
    await fs.promises.mkdir(path.dirname(markerPath), { recursive: true });
    await fs.promises.writeFile(markerPath, new Date().toISOString(), 'utf8');
  } catch {
    // ignore marker write failures
  }

  wizardWindow = new BrowserWindow({
    width: 1080,
    height: 820,
    backgroundColor: '#0b1220',
    autoHideMenuBar: true,
    show: false,
    icon: getIconPath(),
    webPreferences: {
      preload: resolvePackagedAppPath('wizard-preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: false,
    },
  });
  wizardWindow.loadFile(resolvePackagedAppPath('wizard.html'));
  wizardWindow.once('ready-to-show', () => focusWindow(wizardWindow));
  wizardWindow.on('closed', () => {
    wizardWindow = null;
  });
  return wizardWindow;
}

async function finishSetup() {
  const markerPath = path.join(app.getPath('userData'), '.mcp-setup-done');
  try {
    await fs.promises.mkdir(path.dirname(markerPath), { recursive: true });
    await fs.promises.writeFile(markerPath, new Date().toISOString(), 'utf8');
  } catch {
    // ignore marker write failures
  }
  if (wizardWindow && !wizardWindow.isDestroyed()) {
    wizardWindow.close();
  }
  await openDashboardWindow();
}

function installMenu() {
  const template = [
    {
      label: app.name,
      submenu: [
        {
          label: 'Configure IDEs…',
          click: () => {
            openWizardWindow().catch((error) => {
              console.error('Failed to open setup wizard:', error);
            });
          },
        },
        { type: 'separator' },
        { role: 'quit' },
      ],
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
  console.log('[Launcher] bootstrap: checking setup marker');

  ipcMain.handle('setup:detect', async () => {
    const setup = await readSetupModule();
    return setup.detectSetupClients();
  });

  ipcMain.handle('setup:apply', async (_event, ids) => {
    const setup = await readSetupModule();
    return setup.applySetupClients(
      ids,
      setup.buildInstalledAppServerSpec({ serverEntry: getServerEntryPath() }),
    );
  });

  ipcMain.on('setup:finish', () => {
    finishSetup().catch((error) => {
      console.error('Failed to finish setup:', error);
    });
  });

  const markerPath = path.join(app.getPath('userData'), '.mcp-setup-done');
  console.log(
    '[Launcher] bootstrap: marker path =',
    markerPath,
    ', exists =',
    fs.existsSync(markerPath),
  );
  if (!fs.existsSync(markerPath)) {
    console.log('[Launcher] bootstrap: opening wizard window');
    await openWizardWindow();
    return;
  }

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
