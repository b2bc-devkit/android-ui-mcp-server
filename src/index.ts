/**
 * Android MCP Server - Main Entry Point
 * 
 * This server provides MCP (Model Context Protocol) tools for Android device
 * automation using ADB and UIAutomator2.
 */

import { Server } from '@modelcontextprotocol/sdk/server/index.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import * as http from 'http';
import { spawn } from 'child_process';
import QRCode from 'qrcode';
import {
  CallToolRequestSchema,
  ListToolsRequestSchema,
  ErrorCode,
  McpError
} from '@modelcontextprotocol/sdk/types.js';
import { getAdbClient, type AdbClient } from './adb/adbClient.js';
import { getToolDefinitions, executeTool, listTools } from './tools/registry.js';

// Server metadata
const SERVER_NAME = 'Android UI MCP Server';
const SERVER_VERSION = '1.0.0';

interface StartupWifiConfig {
  connectAddress?: string;
  pairingAddress?: string;
  pairingCode?: string;
  alreadyPaired?: boolean;
}

interface CliWifiArgs {
  pairingAddress?: string;
  pairingIp?: string;
  pairingPort?: string;
  pairingCode?: string;
  connectAddress?: string;
  connectIp?: string;
  connectPort?: string;
}

function normalizeBool(value: string | undefined): boolean {
  if (!value) return false;
  const v = value.trim().toLowerCase();
  return v === '1' || v === 'true' || v === 'yes' || v === 'on';
}

function hasCliFlag(...flags: string[]): boolean {
  return process.argv.some((arg) => flags.includes(arg));
}

function getCliArgValue(...flags: string[]): string | undefined {
  for (let i = 0; i < process.argv.length; i++) {
    const arg = process.argv[i];

    for (const flag of flags) {
      if (arg === flag) {
        const next = process.argv[i + 1];
        if (next && !next.startsWith('--')) {
          return next.trim();
        }
      }

      if (arg.startsWith(`${flag}=`)) {
        return arg.slice(flag.length + 1).trim();
      }
    }
  }

  return undefined;
}

function composeAddress(ip?: string, port?: string): string | undefined {
  if (!ip) return undefined;
  if (!port) return ip;
  return `${ip}:${port}`;
}

function getCliWifiConfig(): CliWifiArgs {
  return {
    pairingAddress: getCliArgValue('--pairing-address', '--pair-address', '--adb-pair-address'),
    pairingIp: getCliArgValue('--pairing-ip', '--pair-ip', '--adb-pair-ip'),
    pairingPort: getCliArgValue('--pairing-port', '--pair-port', '--adb-pair-port'),
    pairingCode: getCliArgValue('--pairing-code', '--pair-code', '--adb-pair-code'),
    connectAddress: getCliArgValue('--connect-address', '--adb-connect-address', '--device-address'),
    connectIp: getCliArgValue('--connect-ip', '--device-ip', '--adb-connect-ip'),
    connectPort: getCliArgValue('--connect-port', '--device-port', '--adb-connect-port')
  };
}

function isForcedWifiPromptEnabled(): boolean {
  if (hasCliFlag('--force-wifi-prompt', '--wifi-setup')) {
    return true;
  }

  return normalizeBool(process.env.ADB_WIFI_FORCE_PROMPT);
}

function extractHost(ipWithPort: string): string {
  const idx = ipWithPort.indexOf(':');
  return idx === -1 ? ipWithPort : ipWithPort.slice(0, idx);
}

async function openUrlInBrowser(url: string): Promise<boolean> {
  try {
    if (process.platform === 'win32') {
      const child = spawn('cmd', ['/c', 'start', '', url], {
        detached: true,
        stdio: 'ignore',
        windowsHide: true
      });
      child.unref();
      return true;
    }

    if (process.platform === 'darwin') {
      const child = spawn('open', [url], { detached: true, stdio: 'ignore' });
      child.unref();
      return true;
    }

    const child = spawn('xdg-open', [url], { detached: true, stdio: 'ignore' });
    child.unref();
    return true;
  } catch {
    return false;
  }
}

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

async function runQrPairingSetup(adbClient: AdbClient): Promise<StartupWifiConfig | null> {
  try {
    const qrPayload = adbClient.createWifiQrPairingPayload();
    const qrImageDataUrl = await QRCode.toDataURL(qrPayload.qrPayload, {
      margin: 2,
      width: 360,
      errorCorrectionLevel: 'M'
    });

    let resolvedManualConfig: StartupWifiConfig | null = null;
    let manualResolve: ((value: StartupWifiConfig) => void) | null = null;
    const manualConfigPromise = new Promise<StartupWifiConfig>((resolve) => {
      manualResolve = resolve;
    });

    const setupServer = http.createServer((req, res) => {
      const requestUrl = req.url || '/';

      if (req.method === 'GET' && requestUrl === '/') {
        const htmlContent = `<!doctype html>
<html lang="pl">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>ADB WiFi Startup Setup</title>
    <style>
      body { font-family: Inter, Segoe UI, Roboto, Arial, sans-serif; background:#0f172a; color:#e2e8f0; margin:0; }
      .wrap { max-width: 860px; margin: 24px auto; padding: 24px; }
      .card { background:#111827; border:1px solid #1f2937; border-radius:16px; padding:20px; }
      .qr { display:block; margin:16px auto; width:360px; height:360px; background:white; padding:12px; border-radius:12px; }
      .hint { color:#94a3b8; line-height:1.5; }
      .countdown { margin:12px 0 4px; font-weight:700; color:#fbbf24; }
      .grid { display:grid; grid-template-columns: 1fr 1fr; gap:12px; margin-top:12px; }
      .field { display:flex; flex-direction:column; gap:6px; }
      .field label { color:#cbd5e1; font-size:13px; }
      .field input { background:#0b1220; color:#e2e8f0; border:1px solid #334155; border-radius:8px; padding:10px; outline:none; }
      .field input:focus { border-color:#38bdf8; }
      .field-full { grid-column: 1 / -1; }
      .actions { display:flex; gap:10px; margin-top:14px; }
      button { background:#2563eb; color:white; border:0; border-radius:8px; padding:10px 14px; cursor:pointer; font-weight:600; }
      button:hover { background:#1d4ed8; }
      .status { margin-top:10px; color:#86efac; min-height:20px; }
      code { background:#0b1220; color:#d1fae5; padding:2px 6px; border-radius:6px; }
      @media (max-width: 720px) { .grid { grid-template-columns: 1fr; } }
    </style>
  </head>
  <body>
    <div class="wrap">
      <div class="card">
        <h2>Android Wireless Debugging — Startup Setup</h2>
        <p class="hint">Masz dwie opcje: <strong>zeskanuj QR</strong> albo od razu wpisz ręcznie dane poniżej i kliknij „Użyj ręcznych wartości”.</p>
        <p class="countdown">Kod wygasa za: <span id="qr-countdown">30</span>s</p>
        <img class="qr" src="${qrImageDataUrl}" alt="ADB WiFi Pairing QR" />
        <p class="hint">Service name (QR): <code>${escapeHtml(qrPayload.serviceName)}</code></p>

        <div class="grid">
          <div class="field">
            <label for="pairingIp">Pairing IP</label>
            <input id="pairingIp" placeholder="np. 192.168.1.17" />
          </div>
          <div class="field">
            <label for="pairingPort">Pairing Port</label>
            <input id="pairingPort" placeholder="np. 39483" />
          </div>
          <div class="field field-full">
            <label for="pairingCode">Pairing Code</label>
            <input id="pairingCode" placeholder="np. 466476" />
          </div>
          <div class="field">
            <label for="connectIp">Connect IP</label>
            <input id="connectIp" placeholder="np. 192.168.1.17" />
          </div>
          <div class="field">
            <label for="connectPort">Connect Port</label>
            <input id="connectPort" placeholder="np. 41103" />
          </div>
        </div>

        <div class="actions">
          <button id="manualSubmit">Użyj ręcznych wartości</button>
        </div>
        <p id="manualStatus" class="status"></p>
      </div>
    </div>
    <script>
      (function startCountdown() {
        var secondsLeft = 30;
        var el = document.getElementById('qr-countdown');
        if (!el) return;

        var timer = setInterval(function () {
          secondsLeft -= 1;
          if (secondsLeft <= 0) {
            el.textContent = '0';
            clearInterval(timer);
            return;
          }
          el.textContent = String(secondsLeft);
        }, 1000);
      })();

      var submitBtn = document.getElementById('manualSubmit');
      var statusEl = document.getElementById('manualStatus');

      if (submitBtn) {
        submitBtn.addEventListener('click', async function () {
          var payload = {
            pairingIp: (document.getElementById('pairingIp') || {}).value || '',
            pairingPort: (document.getElementById('pairingPort') || {}).value || '',
            pairingCode: (document.getElementById('pairingCode') || {}).value || '',
            connectIp: (document.getElementById('connectIp') || {}).value || '',
            connectPort: (document.getElementById('connectPort') || {}).value || ''
          };

          try {
            var response = await fetch('/manual-config', {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify(payload)
            });

            var data = await response.json();
            if (!response.ok || !data.success) {
              throw new Error(data.error || 'Nie udało się zapisać danych ręcznych.');
            }

            if (statusEl) {
              statusEl.style.color = '#86efac';
              statusEl.textContent = 'Dane ręczne przyjęte. Wracam do serwera...';
            }
          } catch (err) {
            if (statusEl) {
              statusEl.style.color = '#fca5a5';
              statusEl.textContent = (err && err.message) || 'Błąd zapisu danych ręcznych.';
            }
          }
        });
      }
    </script>
  </body>
</html>`;

        res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
        res.end(htmlContent);
        return;
      }

      if (req.method === 'POST' && requestUrl === '/manual-config') {
        let body = '';
        req.on('data', (chunk) => {
          body += chunk.toString();
        });

        req.on('end', () => {
          try {
            const parsed = JSON.parse(body) as {
              pairingIp?: string;
              pairingPort?: string;
              pairingCode?: string;
              connectIp?: string;
              connectPort?: string;
            };

            const pairingIp = parsed.pairingIp?.trim();
            const pairingPort = parsed.pairingPort?.trim();
            const pairingCode = parsed.pairingCode?.trim();
            const connectIp = parsed.connectIp?.trim();
            const connectPort = parsed.connectPort?.trim();

            const manualConfig: StartupWifiConfig = {
              pairingAddress: composeAddress(pairingIp, pairingPort),
              pairingCode: pairingCode || undefined,
              connectAddress: composeAddress(connectIp, connectPort)
            };

            if (!manualConfig.pairingAddress && !manualConfig.connectAddress) {
              res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
              res.end(JSON.stringify({ success: false, error: 'Podaj pairing IP/port lub connect IP/port.' }));
              return;
            }

            resolvedManualConfig = manualConfig;
            manualResolve?.(manualConfig);
            res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: true }));
          } catch {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Niepoprawny JSON.' }));
          }
        });

        return;
      }

      res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
      res.end('Not found');
    });

    const localPort = await new Promise<number>((resolve, reject) => {
      setupServer.once('error', reject);
      setupServer.listen(0, '127.0.0.1', () => {
        const address = setupServer.address();
        if (!address || typeof address === 'string') {
          reject(new Error('Could not determine startup setup server port'));
          return;
        }
        resolve(address.port);
      });
    });

    const setupUrl = `http://127.0.0.1:${localPort}/`;
    const opened = await openUrlInBrowser(setupUrl);

    if (opened) {
      console.error(`[INFO] Opened startup WiFi setup in browser: ${setupUrl}`);
    } else {
      console.error(`[WARN] Could not auto-open browser. Open manually: ${setupUrl}`);
    }

    console.error('[INFO] Waiting for user choice: scan QR or submit manual values...');

    const qrPairingPromise = (async (): Promise<StartupWifiConfig | null> => {
      const pairingEndpoint = await adbClient.discoverWifiPairingEndpointByServiceName(qrPayload.serviceName, 120000, 1000);

      if (!pairingEndpoint || resolvedManualConfig) {
        return null;
      }

      console.error(`[INFO] Pairing endpoint discovered: ${pairingEndpoint}`);
      const pairResult = await adbClient.pairWifi(pairingEndpoint, qrPayload.password);

      if (!pairResult.success) {
        console.error(`[WARN] QR pairing failed: ${pairResult.error || 'unknown error'}`);
        return null;
      }

      console.error(`[INFO] QR pairing successful: ${pairResult.output || 'OK'}`);
      const host = extractHost(pairingEndpoint);
      const connectAddress = (await adbClient.discoverWifiConnectEndpoint(host)) || undefined;

      if (connectAddress) {
        console.error(`[INFO] Auto-discovered connect endpoint after QR pairing: ${connectAddress}`);
      } else {
        console.error('[WARN] Could not auto-discover connect endpoint after QR pairing.');
      }

      return {
        pairingAddress: pairingEndpoint,
        pairingCode: qrPayload.password,
        connectAddress,
        alreadyPaired: true
      };
    })();

    const chosenConfig = await Promise.race([manualConfigPromise, qrPairingPromise]);
    setupServer.close();

    if (!chosenConfig) {
      console.error('[WARN] Setup window timed out before choice was completed.');
      return null;
    }

    if (chosenConfig.alreadyPaired) {
      return chosenConfig;
    }

    console.error('[INFO] Manual WiFi values submitted from browser UI.');
    return chosenConfig;
  } catch (error: unknown) {
    const err = error as { message?: string };
    console.error(`[WARN] QR pairing setup failed: ${err.message || 'unknown error'}`);
    return null;
  }
}

async function getStartupWifiConfig(forcePrompt: boolean, adbClient: AdbClient): Promise<StartupWifiConfig | null> {
  const cli = getCliWifiConfig();
  const cliPairingAddress = cli.pairingAddress || composeAddress(cli.pairingIp, cli.pairingPort);
  const cliConnectAddress = cli.connectAddress || composeAddress(cli.connectIp, cli.connectPort);

  if (cliPairingAddress || cli.pairingCode || cliConnectAddress) {
    return {
      pairingAddress: cliPairingAddress,
      pairingCode: cli.pairingCode,
      connectAddress: cliConnectAddress
    };
  }

  // Environment-first config for non-interactive launches.
  // Hard migration: only new granular env vars (VS Code settings / servers.json).
  const envPairingIp = process.env.ADB_WIFI_PAIRING_IP?.trim();
  const envPairingPort = process.env.ADB_WIFI_PAIRING_PORT?.trim();
  const envPairingCode = process.env.ADB_WIFI_PAIRING_CODE?.trim();
  const envConnectIp = process.env.ADB_WIFI_CONNECT_IP?.trim();
  const envConnectPort = process.env.ADB_WIFI_CONNECT_PORT?.trim();

  // Build addresses from granular IP/port env vars.
  const composedPairingAddress = composeAddress(envPairingIp, envPairingPort);
  const composedConnectAddress = composeAddress(envConnectIp, envConnectPort);

  if (!forcePrompt) {
    if (composedPairingAddress || envPairingCode || composedConnectAddress) {
      return {
        pairingAddress: composedPairingAddress,
        pairingCode: envPairingCode,
        connectAddress: composedConnectAddress
      };
    }
  }

  // Allow disabling startup prompt.
  if (process.env.ADB_WIFI_STARTUP_PROMPT === '0' || process.env.ADB_WIFI_STARTUP_PROMPT === 'false') {
    return null;
  }

  console.error('\n[SETUP] Android WiFi startup setup will open in browser (QR + manual 5 fields).');
  return runQrPairingSetup(adbClient);
}

/**
 * Initialize and verify ADB connection
 */
async function verifyAdbSetup(): Promise<void> {
  const adb = getAdbClient();
  
  // Check if ADB is installed
  const adbInstalled = await adb.verifyAdb();
  if (!adbInstalled) {
    console.error('[ERROR] ADB is not installed or not in PATH');
    console.error('Please install Android SDK and add adb to your PATH');
    process.exit(1);
  }
  
  console.error('[INFO] ADB verified');

  const forcePrompt = isForcedWifiPromptEnabled();
  if (forcePrompt) {
    console.error('[INFO] Forced WiFi setup prompt enabled (--force-wifi-prompt / --wifi-setup / ADB_WIFI_FORCE_PROMPT).');
  }

  // Optional WiFi pairing/connection bootstrap (env or interactive via /dev/tty).
  const startupWifi = await getStartupWifiConfig(forcePrompt, adb);

  if (startupWifi) {
    const { pairingAddress, pairingCode } = startupWifi;
    let connectAddress = startupWifi.connectAddress;

    if (pairingAddress && pairingCode && !startupWifi.alreadyPaired) {
      console.error(`[INFO] Pairing device via WiFi: ${pairingAddress}`);
      const pairResult = await adb.pairWifi(pairingAddress, pairingCode);

      if (pairResult.success) {
        console.error(`[INFO] Pairing successful: ${pairResult.output || 'OK'}`);

        if (!connectAddress) {
          const host = extractHost(pairingAddress);
          const discovered = await adb.discoverWifiConnectEndpoint(host);

          if (discovered) {
            connectAddress = discovered;
            console.error(`[INFO] Auto-discovered connect endpoint: ${connectAddress}`);
          } else {
            connectAddress = pairingAddress;
            console.error('[WARN] Could not auto-discover connect endpoint; using pairing endpoint as fallback.');
          }
        }
      } else {
        console.error(`[WARN] Pairing failed: ${pairResult.error || 'unknown error'}`);
      }
    }

    if (!connectAddress && pairingAddress) {
      connectAddress = pairingAddress;
    }

    if (connectAddress) {
      console.error(`[INFO] Attempting to connect to device via WiFi: ${connectAddress}`);
      const connectResult = await adb.connectWifi(connectAddress);

      if (connectResult.success) {
        console.error(`[INFO] WiFi connection established: ${connectResult.output}`);
        return;
      }

      console.error(`[WARN] WiFi connection failed: ${connectResult.error}`);
      console.error('[INFO] Falling back to USB connection...');
    }
  }
  
  // Check for connected devices (USB or already connected WiFi)
  const device = await adb.getConnectedDevice();
  if (device) {
    console.error(`[INFO] Device connected: ${device.serial} (${device.model || 'unknown model'})`);
    adb.setDevice(device.serial);
  } else {
    console.error('[WARN] No devices connected. Connect a device with USB debugging enabled or configure ADB WiFi startup values.');
  }
}

/**
 * Create and configure the MCP server
 */
function createServer(): Server {
  const server = new Server(
    {
      name: SERVER_NAME,
      version: SERVER_VERSION
    },
    {
      capabilities: {
        tools: {}
      }
    }
  );
  
  // Handle list_tools request
  server.setRequestHandler(ListToolsRequestSchema, async () => {
    const toolDefs = getToolDefinitions();
    
    return {
      tools: toolDefs.map(tool => ({
        name: tool.name,
        description: tool.description,
        inputSchema: tool.inputSchema
      }))
    };
  });
  
  // Handle call_tool request
  server.setRequestHandler(CallToolRequestSchema, async (request) => {
    const { name, arguments: args } = request.params;
    
    try {
      const result = await executeTool(name, args || {});
      
      return {
        content: [
          {
            type: 'text',
            text: JSON.stringify(result, null, 2)
          }
        ]
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      
      if (err.message?.startsWith('Unknown tool:')) {
        throw new McpError(
          ErrorCode.MethodNotFound,
          `Unknown tool: ${name}`
        );
      }
      
      throw new McpError(
        ErrorCode.InternalError,
        err.message || 'Tool execution failed'
      );
    }
  });
  
  return server;
}

/**
 * Main entry point
 */
async function main(): Promise<void> {
  console.error('='.repeat(50));
  console.error(`${SERVER_NAME} v${SERVER_VERSION}`);
  console.error('Android MCP Server with UIAutomator2 UI Automation');
  console.error('='.repeat(50));
  
  // Verify ADB setup
  await verifyAdbSetup();
  
  // List available tools
  console.error('\n[INFO] Available tools:');
  const availableTools = listTools();
  for (const tool of availableTools) {
    console.error(`  - ${tool.name}`);
  }
  console.error('');
  
  // Create and start the server
  const server = createServer();
  const transport = new StdioServerTransport();
  
  console.error('[INFO] Starting MCP server on stdio...');
  
  await server.connect(transport);
  
  console.error('[INFO] Server connected and ready');
}

// Run the server
main().catch((error) => {
  console.error('[FATAL] Server error:', error);
  process.exit(1);
});
