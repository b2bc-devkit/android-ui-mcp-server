/**
 * Android MCP Server - Main Entry Point
 * 
 * This server provides MCP (Model Context Protocol) tools for Android device
 * automation using ADB and UIAutomator2.
 */

import { Server } from '@modelcontextprotocol/sdk/server/index.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import * as http from 'http';
import { promises as fs } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawn } from 'child_process';
import { Server as SocketIOServer } from 'socket.io';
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
const CURRENT_FILE_PATH = fileURLToPath(import.meta.url);
const PROJECT_ROOT = path.resolve(path.dirname(CURRENT_FILE_PATH), '..');
const UI_DIST_DIR = path.resolve(PROJECT_ROOT, 'ui', 'dist');

let terminalMirrorSink: ((line: string) => void) | null = null;
const originalConsoleError = console.error.bind(console);

console.error = (...args: unknown[]): void => {
  originalConsoleError(...args);

  try {
    const line = args
      .map((arg) => {
        if (typeof arg === 'string') return arg;
        try {
          return JSON.stringify(arg);
        } catch {
          return String(arg);
        }
      })
      .join(' ')
      .trim();

    if (line) {
      terminalMirrorSink?.(line);
    }
  } catch {
    // no-op
  }
};

interface StartupWifiConfig {
  connectAddress?: string;
  pairingAddress?: string;
  pairingCode?: string;
  alreadyPaired?: boolean;
}

interface AdbRuntimeInfo {
  installed: boolean;
  version?: string;
  message?: string;
}

async function getAdbRuntimeInfo(adbClient: AdbClient): Promise<AdbRuntimeInfo> {
  const installed = await adbClient.verifyAdb();
  if (!installed) {
    return {
      installed: false,
      message: 'ADB not found in PATH'
    };
  }

  const versionResult = await adbClient.getAdbVersion();
  if (!versionResult.success) {
    return {
      installed: true,
      message: versionResult.error || 'ADB detected'
    };
  }

  return {
    installed: true,
    version: versionResult.output || 'ADB detected'
  };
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

function extractPort(ipWithPort: string): number | null {
  const idx = ipWithPort.indexOf(':');
  if (idx === -1) return null;
  const parsed = Number(ipWithPort.slice(idx + 1));
  if (!Number.isInteger(parsed) || parsed < 1 || parsed > 65535) return null;
  return parsed;
}

function parseKnownConnectPorts(): number[] {
  const raw = process.env.ADB_WIFI_KNOWN_CONNECT_PORTS
    ?? '5555,37099,37173,37265,37331,37489,37557';

  const parsed = raw
    .split(',')
    .map((entry) => Number(entry.trim()))
    .filter((port) => Number.isInteger(port) && port >= 1 && port <= 65535);

  return Array.from(new Set(parsed));
}

function getConnectScanLimits(): { maxAttempts: number; perAttemptTimeoutMs: number } {
  const maxAttemptsRaw = Number(process.env.ADB_WIFI_CONNECT_SCAN_LIMIT ?? '4');
  const perAttemptTimeoutRaw = Number(process.env.ADB_WIFI_CONNECT_SCAN_TIMEOUT_MS ?? '2500');

  const maxAttempts = Number.isFinite(maxAttemptsRaw)
    ? Math.min(10, Math.max(1, Math.round(maxAttemptsRaw)))
    : 4;

  const perAttemptTimeoutMs = Number.isFinite(perAttemptTimeoutRaw)
    ? Math.min(10000, Math.max(800, Math.round(perAttemptTimeoutRaw)))
    : 2500;

  return { maxAttempts, perAttemptTimeoutMs };
}

async function discoverConnectEndpointWithRetry(
  adbClient: AdbClient,
  host: string,
  timeoutMs = 15000,
  pollIntervalMs = 1000
): Promise<string | null> {
  const startedAt = Date.now();

  while (Date.now() - startedAt < timeoutMs) {
    const endpoint = await adbClient.discoverWifiConnectEndpoint(host);
    if (endpoint) {
      return endpoint;
    }

    await new Promise((resolve) => setTimeout(resolve, pollIntervalMs));
  }

  return null;
}

async function scanKnownConnectPorts(
  adbClient: AdbClient,
  host: string,
  pairingAddress?: string
): Promise<string | null> {
  const knownPorts = parseKnownConnectPorts();
  const { maxAttempts, perAttemptTimeoutMs } = getConnectScanLimits();
  const pairingPort = pairingAddress ? extractPort(pairingAddress) : null;

  const scanPorts = pairingPort
    ? [pairingPort, ...knownPorts.filter((port) => port !== pairingPort)]
    : knownPorts;

  const limitedPorts = scanPorts.slice(0, maxAttempts);
  console.error(`[INFO] mDNS connect endpoint missing, scanning known ports for ${host} (limit=${limitedPorts.length}, timeout=${perAttemptTimeoutMs}ms each)...`);

  for (const port of limitedPorts) {
    const candidate = `${host}:${port}`;
    console.error(`[INFO] Trying ADB connect candidate: ${candidate}`);
    const result = await adbClient.connectWifi(candidate, perAttemptTimeoutMs);

    if (result.success) {
      console.error(`[INFO] Known-port scan connected successfully: ${candidate}`);
      return candidate;
    }

    console.error(`[WARN] Candidate failed: ${candidate} (${result.error || 'unknown error'})`);
  }

  return null;
}

async function validateConnectedDeviceState(adbClient: AdbClient, expectedAddress: string): Promise<boolean> {
  const devices = await adbClient.listDevices();
  const connectedDevices = devices.filter((device) => device.state === 'device');

  if (connectedDevices.length === 0) {
    console.error('[WARN] ADB connect reported success, but adb devices -l has no device in state "device".');
    return false;
  }

  const host = extractHost(expectedAddress);
  const exactMatch = connectedDevices.find((device) => device.serial === expectedAddress);
  const hostMatch = connectedDevices.find((device) => device.serial.startsWith(`${host}:`));
  const matched = exactMatch || hostMatch;

  if (matched) {
    adbClient.setDevice(matched.serial);
    console.error(`[INFO] Connection validated via adb devices -l: ${matched.serial} (${matched.model || 'unknown model'})`);
    return true;
  }

  console.error(`[WARN] Connected devices found, but none match expected WiFi host ${host}.`);
  return false;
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

async function pathExists(targetPath: string): Promise<boolean> {
  try {
    await fs.access(targetPath);
    return true;
  } catch {
    return false;
  }
}

function logPrefixedOutput(prefix: string, chunk: string | Buffer): void {
  const text = chunk.toString();
  const lines = text.split(/\r?\n/).map((line) => line.trimEnd()).filter(Boolean);
  for (const line of lines) {
    console.error(`${prefix} ${line}`);
  }
}

async function runNpmBuildUi(cwd: string): Promise<boolean> {
  const npmExecutable = process.platform === 'win32' ? 'npm.cmd' : 'npm';

  return new Promise((resolve) => {
    const child = spawn(npmExecutable, ['run', 'build:ui'], {
      cwd,
      stdio: ['ignore', 'pipe', 'pipe']
    });

    child.stdout?.on('data', (chunk) => logPrefixedOutput('[UI BUILD]', chunk));
    child.stderr?.on('data', (chunk) => logPrefixedOutput('[UI BUILD]', chunk));

    child.on('error', (error) => {
      console.error(`[WARN] Failed to start UI build process: ${error.message}`);
      resolve(false);
    });

    child.on('close', (code) => {
      if (code === 0) {
        resolve(true);
        return;
      }

      console.error(`[WARN] UI build process exited with code ${code ?? 'unknown'}.`);
      resolve(false);
    });
  });
}

async function ensureStartupUiBuildArtifacts(): Promise<boolean> {
  const uiIndexPath = path.join(UI_DIST_DIR, 'index.html');

  if (await pathExists(uiIndexPath)) {
    return true;
  }

  console.error('[INFO] Startup UI build artifacts missing. Running `npm run build:ui` automatically...');
  const buildOk = await runNpmBuildUi(PROJECT_ROOT);

  if (!buildOk) {
    return false;
  }

  const existsAfterBuild = await pathExists(uiIndexPath);
  if (!existsAfterBuild) {
    console.error('[WARN] UI build command completed, but ui/dist/index.html is still missing.');
    return false;
  }

  console.error('[INFO] Startup UI build artifacts generated successfully.');
  return true;
}

async function runQrPairingSetup(adbClient: AdbClient): Promise<StartupWifiConfig | null> {
  const previousTerminalMirrorSink = terminalMirrorSink;

  try {
    const setupTimeoutMsRaw = Number(process.env.ADB_WIFI_SETUP_TIMEOUT_MS ?? '180000');
    const setupTimeoutMs = Number.isFinite(setupTimeoutMsRaw) && setupTimeoutMsRaw > 0
      ? setupTimeoutMsRaw
      : 180000;
    const setupStartedAt = Date.now();

    type SetupStatusLevel = 'info' | 'warn' | 'error';
    type SetupPhase =
      | 'init'
      | 'waiting-choice'
      | 'waiting-pairing-method'
      | 'discovering-pairing-endpoint'
      | 'pairing'
      | 'discovering-connect-endpoint'
      | 'waiting-connect-endpoint'
      | 'waiting-manual-fallback'
      | 'completed'
      | 'finished'
      | 'timeout'
      | 'error';

    type TransportChoice = 'usb' | 'wifi';
    type PairingMethodChoice = 'qr' | 'manual' | 'skip';

    const diagnosticsLog: string[] = [];
    let setupPhase: SetupPhase = 'init';
    let setupStatusMessage = 'Inicjalizacja setupu WiFi...';
    let setupStatusLevel: SetupStatusLevel = 'info';
    let highlightConnectManual = false;
    let selectedTransport: TransportChoice | null = null;
    let selectedPairingMethod: PairingMethodChoice | null = null;
    let suggestedConnectAddress: string | undefined;

    const getDiagnosticsSnapshot = (): {
      phase: SetupPhase;
      statusLevel: SetupStatusLevel;
      statusMessage: string;
      elapsedMs: number;
      timeoutMs: number;
      logs: string[];
      highlightConnectManual: boolean;
      transport: TransportChoice | null;
      pairingMethod: PairingMethodChoice | null;
      suggestedConnectAddress?: string;
    } => ({
      phase: setupPhase,
      statusLevel: setupStatusLevel,
      statusMessage: setupStatusMessage,
      elapsedMs: Date.now() - setupStartedAt,
      timeoutMs: setupTimeoutMs,
      logs: [...diagnosticsLog],
      highlightConnectManual,
      transport: selectedTransport,
      pairingMethod: selectedPairingMethod,
      suggestedConnectAddress
    });

    let socketServer: SocketIOServer | null = null;

    terminalMirrorSink = (line: string): void => {
      const mirroredLine = `[${new Date().toISOString()}] [TERMINAL] ${line}`;
      diagnosticsLog.push(mirroredLine);
      if (diagnosticsLog.length > 1000) {
        diagnosticsLog.splice(0, diagnosticsLog.length - 1000);
      }

      socketServer?.emit('diagnostic-log', {
        level: 'info',
        message: line,
        line: mirroredLine,
        ts: Date.now()
      });
      socketServer?.emit('diagnostic-snapshot', getDiagnosticsSnapshot());
    };

    const pushDiagnostic = (level: SetupStatusLevel, message: string): void => {
      const line = `[${new Date().toISOString()}] [${level.toUpperCase()}] ${message}`;
      diagnosticsLog.push(line);
      if (diagnosticsLog.length > 1000) {
        diagnosticsLog.splice(0, diagnosticsLog.length - 1000);
      }
      console.error(`[${level.toUpperCase()}] ${message}`);
      socketServer?.emit('diagnostic-log', {
        level,
        message,
        line,
        ts: Date.now()
      });
      socketServer?.emit('diagnostic-snapshot', getDiagnosticsSnapshot());
    };

    const updateSetupStatus = (phase: SetupPhase, level: SetupStatusLevel, message: string): void => {
      setupPhase = phase;
      setupStatusLevel = level;
      setupStatusMessage = message;
      pushDiagnostic(level, `${phase}: ${message}`);
    };

    updateSetupStatus('init', 'info', `Rozpoczęto setup (timeout: ${Math.round(setupTimeoutMs / 1000)}s).`);

    const startupUiReady = await ensureStartupUiBuildArtifacts();
    if (!startupUiReady) {
      pushDiagnostic('warn', 'Startup UI build is unavailable. Browser may show fallback message with manual build hint.');
    }

    const qrPayload = adbClient.createWifiQrPairingPayload();
    const adbRuntimeInfo = await getAdbRuntimeInfo(adbClient);
    const qrImageDataUrl = await QRCode.toDataURL(qrPayload.qrPayload, {
      margin: 2,
      width: 360,
      errorCorrectionLevel: 'M'
    });

    let transportResolve: ((value: TransportChoice) => void) | null = null;
    let methodResolve: ((value: PairingMethodChoice) => void) | null = null;
    let manualPairResolve: ((value: StartupWifiConfig) => void) | null = null;
    let connectResolve: ((value: StartupWifiConfig) => void) | null = null;
    let usbConnectResolve: ((value: number) => void) | null = null;
    let usbConnectRequests = 0;

    const transportPromise = new Promise<TransportChoice>((resolve) => {
      transportResolve = resolve;
    });

    const methodPromise = new Promise<PairingMethodChoice>((resolve) => {
      methodResolve = resolve;
    });

    const manualPairPromise = new Promise<StartupWifiConfig>((resolve) => {
      manualPairResolve = resolve;
    });

    const connectPromise = new Promise<StartupWifiConfig>((resolve) => {
      connectResolve = resolve;
    });

    const waitForUsbConnectRequest = (lastSeenRequest: number, timeoutMs: number): Promise<number | 'timeout'> =>
      new Promise((resolve) => {
        if (usbConnectRequests > lastSeenRequest) {
          resolve(usbConnectRequests);
          return;
        }

        const timer = setTimeout(() => {
          usbConnectResolve = null;
          resolve('timeout');
        }, timeoutMs);

        usbConnectResolve = (nextRequestId: number) => {
          clearTimeout(timer);
          usbConnectResolve = null;
          resolve(nextRequestId);
        };
      });

    const parseJsonBody = (req: http.IncomingMessage): Promise<Record<string, unknown>> =>
      new Promise((resolve, reject) => {
        let body = '';
        req.on('data', (chunk) => {
          body += chunk.toString();
        });
        req.on('end', () => {
          try {
            const parsed = body ? JSON.parse(body) : {};
            resolve(parsed as Record<string, unknown>);
          } catch (error) {
            reject(error);
          }
        });
        req.on('error', reject);
      });

    const uiDistDir = UI_DIST_DIR;
    const contentTypeByExtension: Record<string, string> = {
      '.html': 'text/html; charset=utf-8',
      '.js': 'application/javascript; charset=utf-8',
      '.mjs': 'application/javascript; charset=utf-8',
      '.css': 'text/css; charset=utf-8',
      '.json': 'application/json; charset=utf-8',
      '.svg': 'image/svg+xml',
      '.png': 'image/png',
      '.jpg': 'image/jpeg',
      '.jpeg': 'image/jpeg',
      '.ico': 'image/x-icon',
      '.map': 'application/json; charset=utf-8'
    };

    const serveUiFile = async (res: http.ServerResponse, relativePath: string): Promise<boolean> => {
      const safeRelativePath = relativePath.replace(/^\/+/, '');
      const absolutePath = path.resolve(uiDistDir, safeRelativePath);

      if (!absolutePath.startsWith(uiDistDir)) {
        return false;
      }

      try {
        const data = await fs.readFile(absolutePath);
        const extension = path.extname(absolutePath).toLowerCase();
        const contentType = contentTypeByExtension[extension] || 'application/octet-stream';
        res.writeHead(200, { 'Content-Type': contentType, 'Cache-Control': 'no-store' });
        res.end(data);
        return true;
      } catch {
        return false;
      }
    };

    const setupServer = http.createServer(async (req, res) => {
      const requestUrl = req.url || '/';
      const parsedUrl = new URL(requestUrl, 'http://127.0.0.1');
      const pathname = parsedUrl.pathname;

      if (req.method === 'GET' && (pathname === '/bootstrap' || pathname === '/bootstrap/')) {
        res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' });
        res.end(JSON.stringify({
          qrImageDataUrl,
          serviceName: qrPayload.serviceName,
          adb: adbRuntimeInfo,
          diagnostics: getDiagnosticsSnapshot()
        }));
        return;
      }

      if (req.method === 'GET' && (pathname === '/' || pathname === '/index.html')) {
        const served = await serveUiFile(res, 'index.html');
        if (!served) {
          res.writeHead(500, { 'Content-Type': 'text/plain; charset=utf-8' });
          res.end('UI build is missing. Run: npm run build:ui');
        }
        return;
      }

      if (
        req.method === 'GET'
        && !pathname.startsWith('/socket.io')
        && pathname !== '/status'
        && !pathname.startsWith('/wizard/')
      ) {
        const served = await serveUiFile(res, pathname);
        if (served) {
          return;
        }
      }

      if (req.method === 'GET' && (pathname === '/' || pathname === '')) {
        const initialDiagnosticsPayload = JSON.stringify(getDiagnosticsSnapshot()).replace(/</g, '\\u003c');
        const htmlContent = `<!doctype html>
<html lang="pl">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>ADB WiFi Startup Setup</title>
    <style>
      * { box-sizing: border-box; }
      body { font-family: Inter, Segoe UI, Roboto, Arial, sans-serif; background:#0f172a; color:#e2e8f0; margin:0; min-height:100vh; }
      .wrap { width:100%; max-width:100%; margin:0; padding:18px; }
      .card { width:100%; background:#111827; border:1px solid #1f2937; border-radius:16px; padding:20px; }
      .toolbar { display:flex; justify-content:flex-end; margin-bottom:8px; }
      .lang-select { background:#0b1220; color:#e2e8f0; border:1px solid #334155; border-radius:8px; padding:8px 10px; }
      .content-grid { display:grid; grid-template-columns: minmax(460px, 1.15fr) minmax(380px, 1fr); gap:16px; align-items:start; width:100%; }
      .methods-col, .diag-col { width:100%; min-width:0; }
      .wizard-scroll { max-height: calc(100vh - 120px); overflow:auto; padding-right:4px; }
      .wizard-progress { margin:12px 0 24px; }
      .wizard-progress-row { display:flex; justify-content:space-between; align-items:center; margin-bottom:6px; }
      .wizard-progress-label { color:#cbd5e1; font-size:12px; }
      .wizard-progress-value { color:#bfdbfe; font-size:12px; font-weight:700; }
      .wizard-progress-track { width:100%; height:14px; background:#1f2937; border-radius:999px; overflow:hidden; }
      .wizard-progress-fill { height:100%; width:0%; background:linear-gradient(90deg,#38bdf8,#22c55e); transition:width .25s ease; }
      #titleMain { text-align:center; margin-top:0; }
      .qr { display:block; margin:16px auto; width:320px; height:320px; background:white; padding:12px; border-radius:12px; }
      .hint { color:#94a3b8; line-height:1.5; }
      .method { border-radius:12px; border:1px solid #334155; padding:14px; margin-top:12px; }
      .method-qr { background:rgba(30, 64, 175, 0.12); border-color:#3b82f6; }
      .method-manual { background:rgba(15, 118, 110, 0.12); border-color:#14b8a6; }
      .method-guided { border-color:#f59e0b !important; box-shadow: 0 0 0 2px rgba(245, 158, 11, 0.25) inset; }
      .wizard-step { border:1px solid #334155; border-radius:12px; padding:14px; margin-top:12px; background:#0b1220; }
      .wizard-step.active { border-color:#38bdf8; box-shadow: 0 0 0 1px rgba(56, 189, 248, 0.5) inset; }
      .wizard-step.done { border-color:#22c55e; }
      .wizard-title { font-size:14px; font-weight:700; margin-bottom:8px; color:#dbeafe; }
      .wizard-actions { display:flex; flex-wrap:wrap; gap:10px; margin-top:8px; }
      .btn-secondary { background:#334155; }
      .btn-secondary:hover { background:#475569; }
      .method-title { margin:0 0 8px; font-size:16px; font-weight:700; }
      .or-wrap { display:flex; justify-content:center; align-items:center; margin:12px 0; }
      .or-badge { background:#7c3aed; color:#ede9fe; border-radius:999px; font-size:12px; font-weight:800; padding:5px 10px; letter-spacing:0.04em; }
      .grid { display:grid; grid-template-columns: 1fr 1fr; gap:12px; margin-top:12px; }
      .field { display:flex; flex-direction:column; gap:6px; }
      .field label { color:#cbd5e1; font-size:13px; }
      .field input { background:#0b1220; color:#e2e8f0; border:1px solid #334155; border-radius:8px; padding:10px; outline:none; }
      .field input:focus { border-color:#38bdf8; }
      .field-guided input { border-color:#f59e0b !important; box-shadow: 0 0 0 1px rgba(245, 158, 11, 0.45) inset; }
      .field-full { grid-column: 1 / -1; }
      .actions { display:flex; gap:10px; margin-top:14px; }
      button { background:#2563eb; color:white; border:0; border-radius:8px; padding:10px 14px; cursor:pointer; font-weight:600; }
      button:hover { background:#1d4ed8; }
      .status { margin-top:10px; color:#86efac; min-height:20px; }
      .diag { border:1px solid #334155; border-radius:12px; padding:12px; background:#020617; width:100%; }
      .diag-head { display:flex; flex-wrap:wrap; gap:8px 12px; align-items:center; margin-bottom:8px; }
      .badge { display:inline-block; padding:2px 8px; border-radius:999px; font-size:12px; font-weight:700; }
      .badge.info { background:#1e3a8a; color:#bfdbfe; }
      .badge.warn { background:#78350f; color:#fde68a; }
      .badge.error { background:#7f1d1d; color:#fecaca; }
      .kv { color:#93c5fd; font-size:12px; }
      .diag-log { margin:0; background:#000; color:#c7f9cc; padding:10px; border-radius:8px; min-height:180px; max-height:280px; overflow:auto; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size:12px; white-space:pre-wrap; }
      code { background:#0b1220; color:#d1fae5; padding:2px 6px; border-radius:6px; }
      @media (max-width: 1150px) { .content-grid { grid-template-columns: 1fr; } }
      @media (max-width: 720px) { .grid { grid-template-columns: 1fr; } }
    </style>
  </head>
  <body>
    <div class="wrap">
      <div class="card">
        <div class="toolbar">
          <select id="localeSelect" class="lang-select" aria-label="Language">
            <option value="pl">Polski</option>
            <option value="en">English</option>
            <option value="de">Deutsch</option>
            <option value="fr">Français</option>
            <option value="ru">Русский</option>
            <option value="es">Español</option>
          </select>
        </div>

        <div class="content-grid">
          <div class="methods-col">
            <div class="wizard-scroll">
              <h2 id="titleMain">Android UI MCP Server - Startup Setup</h2>
              <p class="hint" id="hintMain">Przejdź przez kroki kreatora. Każdy krok odblokowuje kolejny.</p>
              <p class="hint" id="hintManualFallback">Konsola po prawej pokazuje log procesu parowania i łączenia na żywo.</p>

              <div class="wizard-progress">
                <div class="wizard-progress-row">
                  <span id="wizardProgressLabel" class="wizard-progress-label">Postęp</span>
                  <span id="wizardProgressValue" class="wizard-progress-value">1/4</span>
                </div>
                <div class="wizard-progress-track">
                  <div id="wizardProgressFill" class="wizard-progress-fill"></div>
                </div>
              </div>

              <div id="step1" class="wizard-step active">
                <div class="wizard-title">Step 1: Wybierz tryb połączenia</div>
                <div class="wizard-actions">
                  <button id="chooseUsb" class="btn-secondary" type="button" onclick="window.__wizardSelectTransport && window.__wizardSelectTransport('usb')">USB Cable</button>
                  <button id="chooseWifi" type="button" onclick="window.__wizardSelectTransport && window.__wizardSelectTransport('wifi')">WiFi</button>
                </div>
            </div>

              <div id="stepUsb" class="wizard-step" style="display:none;">
                <div class="wizard-title">Step 2 (USB): Instrukcja połączenia</div>
                <p class="hint">1) Podłącz telefon kablem USB.<br/>2) Włącz USB debugging.<br/>3) Zaakceptuj fingerprint RSA na telefonie.<br/>4) Kliknij przycisk kontynuacji.</p>
                <div class="wizard-actions">
                  <button id="confirmUsb" type="button" onclick="window.__wizardConfirmUsb && window.__wizardConfirmUsb()">Kontynuuj z USB</button>
                </div>
              </div>

              <div id="step2Wifi" class="wizard-step" style="display:none;">
                <div class="wizard-title">Step 2 (WiFi): Wybierz metodę parowania</div>
                <div class="wizard-actions">
                  <button id="chooseQr" type="button" onclick="window.__wizardSelectPairingMethod && window.__wizardSelectPairingMethod('qr')">Kod QR</button>
                  <button id="chooseManual" class="btn-secondary" type="button" onclick="window.__wizardSelectPairingMethod && window.__wizardSelectPairingMethod('manual')">Ręczna</button>
                </div>
              </div>

              <div id="step3Qr" class="wizard-step" style="display:none;">
                <div class="wizard-title">Step 3 (QR): Zeskanuj kod i czekaj na sparowanie</div>
                <img class="qr" src="${qrImageDataUrl}" alt="ADB WiFi Pairing QR" />
                <p class="hint"><span id="serviceNameLabel">Service name (QR):</span> <code>${escapeHtml(qrPayload.serviceName)}</code></p>
              </div>

              <div id="step3Manual" class="wizard-step" style="display:none;">
                <div class="wizard-title">Step 3 (Ręczna): Podaj dane parowania</div>
                <div class="grid">
                  <div class="field">
                    <label for="pairingIp" id="labelPairingIp">IP</label>
                    <input id="pairingIp" placeholder="np. 192.168.1.17" />
                  </div>
                  <div class="field">
                    <label for="pairingPort" id="labelPairingPort">PORT</label>
                    <input id="pairingPort" placeholder="np. 39483" />
                  </div>
                  <div class="field field-full">
                    <label for="pairingCode" id="labelPairingCode">KOD</label>
                    <input id="pairingCode" placeholder="np. 466476" />
                  </div>
                </div>
                <div class="wizard-actions">
                  <button id="submitManualPair" type="button" onclick="window.__wizardSubmitManualPair && window.__wizardSubmitManualPair()">Paruj ręcznie</button>
                </div>
              </div>

              <div id="step4Connect" class="wizard-step" style="display:none;">
                <div class="wizard-title">Step 4: Podaj końcowe IP i PORT połączenia</div>
                <div id="manualMethodCard" class="method method-manual" style="margin-top:8px;">
                  <div class="grid" style="margin-top:0;">
                    <div id="connectIpField" class="field">
                      <label for="connectIp" id="labelConnectIp">Connect IP</label>
                      <input id="connectIp" placeholder="np. 192.168.1.17" />
                    </div>
                    <div id="connectPortField" class="field">
                      <label for="connectPort" id="labelConnectPort">Connect Port</label>
                      <input id="connectPort" placeholder="np. 41103" />
                    </div>
                  </div>
                  <div class="actions">
                    <button id="manualSubmit" type="button" onclick="window.__wizardSubmitConnect && window.__wizardSubmitConnect()">Użyj wartości connect</button>
                  </div>
                </div>
              </div>

              <p id="manualStatus" class="status"></p>
            </div>
          </div>

          <div class="diag-col">
            <div class="diag">
              <div class="diag-head">
                <strong id="diagHeader">Diagnostyka procesu łączenia</strong>
                <span id="diagLevel" class="badge info">INFO</span>
                <span class="kv">Faza: <span id="diagPhase">init</span></span>
                <span class="kv">Czas: <span id="diagElapsed">0s</span></span>
                <span class="kv">Timeout: <span id="diagTimeout">${Math.round(setupTimeoutMs / 1000)}s</span></span>
                <span class="kv"><span id="diagLastPollLabel">Ostatni udany poll:</span> <span id="diagLastPoll">nigdy</span></span>
              </div>
              <div id="diagStatusText" class="hint" style="margin-bottom:8px;">Inicjalizacja...</div>
              <pre id="diagConsole" class="diag-log">[INFO] Oczekiwanie na status...</pre>
            </div>
          </div>
        </div>
      </div>
    </div>
    <script src="/socket.io/socket.io.js"></script>
    <script>
      window.__INITIAL_DIAGNOSTICS__ = ${initialDiagnosticsPayload};

      var I18N = {
        pl: {
          titleMain: 'Android UI MCP Server - Startup Setup',
          hintMain: 'Przejdź przez kroki kreatora. Każdy krok odblokowuje kolejny.',
          hintManualFallback: 'Konsola po prawej pokazuje log procesu parowania i łączenia na żywo.',
          wizardProgressLabel: 'Postęp',
          qrMethodTitle: 'Metoda QR',
          manualMethodTitle: 'Metoda ręczna',
          serviceNameLabel: 'Service name (QR):',
          orLabel: 'LUB',
          labelPairingIp: 'Pairing IP',
          labelPairingPort: 'Pairing Port',
          labelPairingCode: 'Pairing Code',
          labelConnectIp: 'Connect IP',
          labelConnectPort: 'Connect Port',
          manualSubmit: 'Użyj ręcznych wartości',
          diagHeader: 'Diagnostyka procesu łączenia',
          diagLastPollLabel: 'Ostatni udany poll:',
          diagLastPollNever: 'nigdy',
          diagLastPollAgo: 's temu',
          diagInit: 'Inicjalizacja...',
          diagScriptStart: 'Uruchomiono skrypt diagnostyczny, łączę z /status...',
          manualSaved: 'Dane ręczne przyjęte. Wracam do serwera...',
          manualSaveError: 'Błąd zapisu danych ręcznych.',
          diagReadError: 'Błąd odczytu statusu diagnostycznego: '
        },
        en: {
          titleMain: 'Android UI MCP Server - Startup Setup',
          hintMain: 'Follow the wizard step by step. Each step unlocks the next one.',
          hintManualFallback: 'The console on the right shows live pairing/connection logs.',
          wizardProgressLabel: 'Progress',
          qrMethodTitle: 'QR method',
          manualMethodTitle: 'Manual method',
          serviceNameLabel: 'Service name (QR):',
          orLabel: 'OR',
          labelPairingIp: 'Pairing IP',
          labelPairingPort: 'Pairing Port',
          labelPairingCode: 'Pairing Code',
          labelConnectIp: 'Connect IP',
          labelConnectPort: 'Connect Port',
          manualSubmit: 'Use manual values',
          diagHeader: 'Connection diagnostics',
          diagLastPollLabel: 'Last successful poll:',
          diagLastPollNever: 'never',
          diagLastPollAgo: 's ago',
          diagInit: 'Initialization...',
          diagScriptStart: 'Diagnostics script started, connecting to /status...',
          manualSaved: 'Manual values accepted. Returning to server...',
          manualSaveError: 'Failed to save manual values.',
          diagReadError: 'Failed to read diagnostics status: '
        },
        de: {
          titleMain: 'Android UI MCP Server - Startup Setup',
                    wizardProgressLabel: 'Fortschritt',
          hintMain: 'Sie haben zwei Optionen: QR scannen oder Werte unten manuell eingeben und auf „Manuelle Werte verwenden“ klicken.',
          hintManualFallback: 'Wenn das Telefon lange „Gerät wird gekoppelt...“ anzeigt, verwenden Sie die manuellen Felder unten.',
          qrMethodTitle: 'QR-Methode',
          manualMethodTitle: 'Manuelle Methode',
          serviceNameLabel: 'Dienstname (QR):',
          orLabel: 'ODER',
          labelPairingIp: 'Pairing-IP',
          labelPairingPort: 'Pairing-Port',
          labelPairingCode: 'Pairing-Code',
          labelConnectIp: 'Connect-IP',
          labelConnectPort: 'Connect-Port',
          manualSubmit: 'Manuelle Werte verwenden',
          diagHeader: 'Verbindungsdiagnose',
          diagLastPollLabel: 'Letzte erfolgreiche Abfrage:',
          diagLastPollNever: 'nie',
          diagLastPollAgo: 's her',
          diagInit: 'Initialisierung...',
          diagScriptStart: 'Diagnose-Skript gestartet, Verbindung zu /status...',
          manualSaved: 'Manuelle Werte übernommen. Zurück zum Server...',
          manualSaveError: 'Manuelle Werte konnten nicht gespeichert werden.',
          diagReadError: 'Fehler beim Lesen des Diagnose-Status: '
        },
        fr: {
          titleMain: 'Android UI MCP Server - Startup Setup',
                    wizardProgressLabel: 'Progression',
          hintMain: 'Vous avez deux options : scanner le QR ou saisir les valeurs manuellement ci-dessous puis cliquer sur « Utiliser les valeurs manuelles ».',
          hintManualFallback: 'Si le téléphone reste sur « Appairage de l\'appareil... », utilisez les champs manuels ci-dessous.',
          qrMethodTitle: 'Méthode QR',
          manualMethodTitle: 'Méthode manuelle',
          serviceNameLabel: 'Nom du service (QR) :',
          orLabel: 'OU',
          labelPairingIp: 'IP Pairing',
          labelPairingPort: 'Port Pairing',
          labelPairingCode: 'Code Pairing',
          labelConnectIp: 'IP Connect',
          labelConnectPort: 'Port Connect',
          manualSubmit: 'Utiliser les valeurs manuelles',
          diagHeader: 'Diagnostic de connexion',
          diagLastPollLabel: 'Dernier polling réussi :',
          diagLastPollNever: 'jamais',
          diagLastPollAgo: 's il y a',
          diagInit: 'Initialisation...',
          diagScriptStart: 'Script de diagnostic démarré, connexion à /status...',
          manualSaved: 'Valeurs manuelles acceptées. Retour au serveur...',
          manualSaveError: 'Échec de l\'enregistrement des valeurs manuelles.',
          diagReadError: 'Échec de lecture du statut diagnostic : '
        },
        ru: {
          titleMain: 'Android UI MCP Server - Startup Setup',
                    wizardProgressLabel: 'Прогресс',
          hintMain: 'Есть два варианта: сканировать QR или вручную ввести данные ниже и нажать «Использовать ручные значения».',
          hintManualFallback: 'Если телефон долго показывает «Сопряжение устройства...», используйте ручные поля ниже.',
          qrMethodTitle: 'Метод QR',
          manualMethodTitle: 'Ручной метод',
          serviceNameLabel: 'Имя сервиса (QR):',
          orLabel: 'ИЛИ',
          labelPairingIp: 'Pairing IP',
          labelPairingPort: 'Pairing Port',
          labelPairingCode: 'Pairing Code',
          labelConnectIp: 'Connect IP',
          labelConnectPort: 'Connect Port',
          manualSubmit: 'Использовать ручные значения',
          diagHeader: 'Диагностика подключения',
          diagLastPollLabel: 'Последний успешный опрос:',
          diagLastPollNever: 'никогда',
          diagLastPollAgo: 'с назад',
          diagInit: 'Инициализация...',
          diagScriptStart: 'Скрипт диагностики запущен, подключение к /status...',
          manualSaved: 'Ручные значения приняты. Возврат к серверу...',
          manualSaveError: 'Не удалось сохранить ручные значения.',
          diagReadError: 'Ошибка чтения статуса диагностики: '
        },
        es: {
          titleMain: 'Android UI MCP Server - Startup Setup',
                    wizardProgressLabel: 'Progreso',
          hintMain: 'Tienes dos opciones: escanear QR o introducir los valores manualmente abajo y pulsar «Usar valores manuales».',
          hintManualFallback: 'Si el teléfono se queda en «Emparejando dispositivo...», usa los campos manuales de abajo.',
          qrMethodTitle: 'Método QR',
          manualMethodTitle: 'Método manual',
          serviceNameLabel: 'Nombre del servicio (QR):',
          orLabel: 'O',
          labelPairingIp: 'IP de pairing',
          labelPairingPort: 'Puerto de pairing',
          labelPairingCode: 'Código de pairing',
          labelConnectIp: 'IP de conexión',
          labelConnectPort: 'Puerto de conexión',
          manualSubmit: 'Usar valores manuales',
          diagHeader: 'Diagnóstico de conexión',
          diagLastPollLabel: 'Último sondeo exitoso:',
          diagLastPollNever: 'nunca',
          diagLastPollAgo: 's atrás',
          diagInit: 'Inicialización...',
          diagScriptStart: 'Script de diagnóstico iniciado, conectando con /status...',
          manualSaved: 'Valores manuales aceptados. Volviendo al servidor...',
          manualSaveError: 'No se pudieron guardar los valores manuales.',
          diagReadError: 'Error al leer estado de diagnóstico: '
        }
      };

      function detectLocale() {
        var supported = ['pl', 'en', 'de', 'fr', 'ru', 'es'];
        var langs = [];
        if (Array.isArray(navigator.languages)) langs = navigator.languages.slice();
        if (navigator.language) langs.push(navigator.language);

        for (var i = 0; i < langs.length; i++) {
          var normalized = String(langs[i] || '').toLowerCase();
          if (!normalized) continue;
          var shortCode = normalized.split('-')[0];
          if (supported.indexOf(shortCode) !== -1) return shortCode;
        }
        return 'en';
      }

      var activeLocale = detectLocale();
      var localeSelectEl = document.getElementById('localeSelect');

      function tr(key) {
        var table = I18N[activeLocale] || I18N.en;
        return table[key] || I18N.en[key] || key;
      }

      function setText(id, key) {
        var el = document.getElementById(id);
        if (el) el.textContent = tr(key);
      }

      function applyLocale(locale) {
        if (!I18N[locale]) locale = 'en';
        activeLocale = locale;
        document.documentElement.lang = locale;

        setText('titleMain', 'titleMain');
        setText('hintMain', 'hintMain');
        setText('hintManualFallback', 'hintManualFallback');
        setText('wizardProgressLabel', 'wizardProgressLabel');
        setText('qrMethodTitle', 'qrMethodTitle');
        setText('manualMethodTitle', 'manualMethodTitle');
        setText('serviceNameLabel', 'serviceNameLabel');
        setText('orLabel', 'orLabel');
        setText('labelPairingIp', 'labelPairingIp');
        setText('labelPairingPort', 'labelPairingPort');
        setText('labelPairingCode', 'labelPairingCode');
        setText('labelConnectIp', 'labelConnectIp');
        setText('labelConnectPort', 'labelConnectPort');
        setText('manualSubmit', 'manualSubmit');
        setText('diagHeader', 'diagHeader');
        setText('diagLastPollLabel', 'diagLastPollLabel');

        var pairingIpInput = document.getElementById('pairingIp');
        var pairingPortInput = document.getElementById('pairingPort');
        var pairingCodeInput = document.getElementById('pairingCode');
        var connectIpInput = document.getElementById('connectIp');
        var connectPortInput = document.getElementById('connectPort');

        if (pairingIpInput) pairingIpInput.setAttribute('placeholder', 'e.g. 192.168.1.17');
        if (pairingPortInput) pairingPortInput.setAttribute('placeholder', 'e.g. 39483');
        if (pairingCodeInput) pairingCodeInput.setAttribute('placeholder', 'e.g. 466476');
        if (connectIpInput) connectIpInput.setAttribute('placeholder', 'e.g. 192.168.1.17');
        if (connectPortInput) connectPortInput.setAttribute('placeholder', 'e.g. 41103');

        if (locale === 'pl') {
          if (pairingIpInput) pairingIpInput.setAttribute('placeholder', 'np. 192.168.1.17');
          if (pairingPortInput) pairingPortInput.setAttribute('placeholder', 'np. 39483');
          if (pairingCodeInput) pairingCodeInput.setAttribute('placeholder', 'np. 466476');
          if (connectIpInput) connectIpInput.setAttribute('placeholder', 'np. 192.168.1.17');
          if (connectPortInput) connectPortInput.setAttribute('placeholder', 'np. 41103');
        }

        var st = document.getElementById('diagStatusText');
        if (st && (!st.textContent || st.textContent === 'Inicjalizacja...')) {
          st.textContent = tr('diagInit');
        }

        var lastPollText = document.getElementById('diagLastPoll');
        if (lastPollText && (!lastPollText.textContent || lastPollText.textContent === 'nigdy' || lastPollText.textContent === 'never')) {
          lastPollText.textContent = tr('diagLastPollNever');
        }

        if (localeSelectEl && localeSelectEl.value !== locale) {
          localeSelectEl.value = locale;
        }
      }

      if (localeSelectEl) {
        localeSelectEl.value = activeLocale;
        localeSelectEl.addEventListener('change', function () {
          applyLocale(localeSelectEl.value || 'en');
        });
      }

      applyLocale(activeLocale);

      var submitBtn = document.getElementById('manualSubmit');
      var chooseUsbBtn = document.getElementById('chooseUsb');
      var chooseWifiBtn = document.getElementById('chooseWifi');
      var chooseQrBtn = document.getElementById('chooseQr');
      var chooseManualBtn = document.getElementById('chooseManual');
      var submitManualPairBtn = document.getElementById('submitManualPair');
      var confirmUsbBtn = document.getElementById('confirmUsb');
      var statusEl = document.getElementById('manualStatus');
      var diagLevelEl = document.getElementById('diagLevel');
      var diagPhaseEl = document.getElementById('diagPhase');
      var diagElapsedEl = document.getElementById('diagElapsed');
      var diagStatusTextEl = document.getElementById('diagStatusText');
      var diagConsoleEl = document.getElementById('diagConsole');
      var diagLastPollEl = document.getElementById('diagLastPoll');
      var manualMethodCardEl = document.getElementById('manualMethodCard');
      var connectIpFieldEl = document.getElementById('connectIpField');
      var connectPortFieldEl = document.getElementById('connectPortField');
      var lastLogSize = 0;
      var lastKnownElapsedMs = 0;
      var lastKnownElapsedAt = Date.now();
      var lastSuccessfulPollAt = 0;
      var pollInFlight = false;
      var socket = null;

      var step1El = document.getElementById('step1');
      var stepUsbEl = document.getElementById('stepUsb');
      var step2WifiEl = document.getElementById('step2Wifi');
      var step3QrEl = document.getElementById('step3Qr');
      var step3ManualEl = document.getElementById('step3Manual');
      var step4ConnectEl = document.getElementById('step4Connect');
      var wizardScrollEl = document.querySelector('.wizard-scroll');
      var wizardProgressValueEl = document.getElementById('wizardProgressValue');
      var wizardProgressFillEl = document.getElementById('wizardProgressFill');

      function markStep(element, state) {
        if (!element) return;
        element.classList.remove('active');
        element.classList.remove('done');
        if (state === 'active') element.classList.add('active');
        if (state === 'done') element.classList.add('done');
      }

      function getVisibleWizardSteps() {
        return [step1El, stepUsbEl, step2WifiEl, step3QrEl, step3ManualEl, step4ConnectEl].filter(function (step) {
          return !!(step && step.style.display !== 'none');
        });
      }

      function updateWizardProgress() {
        var visibleSteps = getVisibleWizardSteps();
        if (!visibleSteps.length) return;

        var activeIndex = visibleSteps.findIndex(function (step) {
          return step.classList.contains('active');
        });

        if (activeIndex < 0) {
          activeIndex = visibleSteps.findIndex(function (step) {
            return step.classList.contains('done');
          });
        }

        var current = Math.max(1, activeIndex + 1);
        var total = visibleSteps.length;
        var ratio = total > 0 ? (current / total) : 0;

        if (wizardProgressValueEl) {
          wizardProgressValueEl.textContent = current + '/' + total;
        }
        if (wizardProgressFillEl) {
          wizardProgressFillEl.style.width = Math.max(0, Math.min(100, Math.round(ratio * 100))) + '%';
        }
      }

      function scrollWizardToActiveStep() {
        if (!wizardScrollEl) return;
        var activeStep = wizardScrollEl.querySelector('.wizard-step.active');
        if (!activeStep) return;

        try {
          activeStep.scrollIntoView({ behavior: 'smooth', block: 'nearest', inline: 'nearest' });
        } catch (error) {
          activeStep.scrollIntoView();
        }
      }

      function showStep(element, isVisible) {
        if (!element) return;
        element.style.display = isVisible ? '' : 'none';
      }

      function postJson(url, payload) {
        return fetch(url, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(payload || {})
        });
      }

      function activateUsbFlow() {
        showStep(stepUsbEl, true);
        showStep(step2WifiEl, false);
        showStep(step3QrEl, false);
        showStep(step3ManualEl, false);
        showStep(step4ConnectEl, false);
        markStep(step1El, 'done');
        markStep(stepUsbEl, 'active');
        updateWizardProgress();
        scrollWizardToActiveStep();
      }

      function activateWifiFlow() {
        showStep(stepUsbEl, false);
        showStep(step2WifiEl, true);
        markStep(step1El, 'done');
        markStep(step2WifiEl, 'active');
        updateWizardProgress();
        scrollWizardToActiveStep();
      }

      function activateQrFlow() {
        showStep(step3QrEl, true);
        showStep(step3ManualEl, false);
        showStep(step4ConnectEl, true);
        markStep(step2WifiEl, 'done');
        markStep(step3QrEl, 'active');
        markStep(step4ConnectEl, 'active');
        updateWizardProgress();
        scrollWizardToActiveStep();
      }

      function activateManualFlow() {
        showStep(step3QrEl, false);
        showStep(step3ManualEl, true);
        showStep(step4ConnectEl, true);
        markStep(step2WifiEl, 'done');
        markStep(step3ManualEl, 'active');
        markStep(step4ConnectEl, 'active');
        updateWizardProgress();
        scrollWizardToActiveStep();
      }

      function applyGuidedConnectFallback(enabled) {
        if (manualMethodCardEl) {
          manualMethodCardEl.classList.toggle('method-guided', !!enabled);
        }
        if (connectIpFieldEl) {
          connectIpFieldEl.classList.toggle('field-guided', !!enabled);
        }
        if (connectPortFieldEl) {
          connectPortFieldEl.classList.toggle('field-guided', !!enabled);
        }
      }

      function refreshElapsedClock() {
        if (!diagElapsedEl) return;
        var elapsedMs = Math.max(0, lastKnownElapsedMs + (Date.now() - lastKnownElapsedAt));
        diagElapsedEl.textContent = Math.round(elapsedMs / 1000) + 's';
      }

      function refreshLastPollClock() {
        if (!diagLastPollEl) return;
        if (!lastSuccessfulPollAt) {
          diagLastPollEl.textContent = tr('diagLastPollNever');
          return;
        }

        var deltaSec = Math.max(0, Math.floor((Date.now() - lastSuccessfulPollAt) / 1000));
        diagLastPollEl.textContent = deltaSec + tr('diagLastPollAgo');
      }

      function getStatusUrl() {
        try {
          return new URL('/status', window.location.href).toString();
        } catch (error) {
          return '/status';
        }
      }

      if (diagStatusTextEl) {
        diagStatusTextEl.textContent = tr('diagScriptStart');
      }

      window.addEventListener('error', function (event) {
        if (!diagConsoleEl) return;
        var now = new Date().toISOString();
        var msg = (event && event.message) ? event.message : 'Unknown script error';
        diagConsoleEl.textContent = diagConsoleEl.textContent + '\n[' + now + '] [ERROR] JS: ' + msg;
        diagConsoleEl.scrollTop = diagConsoleEl.scrollHeight;
      });

      function renderDiagnostics(data) {
        if (!data) return;

        var level = (data.statusLevel || 'info').toLowerCase();
        var levelLabel = level.toUpperCase();
        if (diagLevelEl) {
          diagLevelEl.textContent = levelLabel;
          diagLevelEl.className = 'badge ' + (level === 'warn' || level === 'error' ? level : 'info');
        }
        if (diagPhaseEl) {
          diagPhaseEl.textContent = String(data.phase || 'unknown');
        }
        if (diagElapsedEl) {
          var elapsedMs = Number(data.elapsedMs || 0);
          lastKnownElapsedMs = Math.max(0, elapsedMs);
          lastKnownElapsedAt = Date.now();
          refreshElapsedClock();
        }
        if (diagStatusTextEl) {
          diagStatusTextEl.textContent = String(data.statusMessage || '');
        }

        applyGuidedConnectFallback(!!data.highlightConnectManual);

        if (data.transport === 'wifi') {
          activateWifiFlow();
        }

        if (data.pairingMethod === 'qr') {
          activateQrFlow();
        } else if (data.pairingMethod === 'manual') {
          activateManualFlow();
        }

        if (data.suggestedConnectAddress) {
          var parts = String(data.suggestedConnectAddress).split(':');
          if (parts.length >= 2) {
            var connectIpInput = document.getElementById('connectIp');
            var connectPortInput = document.getElementById('connectPort');
            if (connectIpInput && !connectIpInput.value) connectIpInput.value = parts[0];
            if (connectPortInput && !connectPortInput.value) connectPortInput.value = parts[1];
          }
        }

        if (diagConsoleEl && Array.isArray(data.logs)) {
          var joined = data.logs.join('\n');
          diagConsoleEl.textContent = joined || '[INFO] Brak logów.';

          if (data.logs.length !== lastLogSize) {
            diagConsoleEl.scrollTop = diagConsoleEl.scrollHeight;
            lastLogSize = data.logs.length;
          }
        }
      }

      function bindSocket() {
        if (!window.io) {
          if (diagConsoleEl) {
            diagConsoleEl.textContent = diagConsoleEl.textContent + '\n[' + new Date().toISOString() + '] [ERROR] Socket.IO client not loaded.';
          }
          return;
        }

        socket = window.io({ path: '/socket.io', transports: ['websocket'] });

        socket.on('connect', function () {
          if (diagConsoleEl) {
            diagConsoleEl.textContent = diagConsoleEl.textContent + '\n[' + new Date().toISOString() + '] [INFO] Socket connected via WebSocket.';
            diagConsoleEl.scrollTop = diagConsoleEl.scrollHeight;
          }
        });

        socket.on('connect_error', function (err) {
          if (diagConsoleEl) {
            var reason = (err && err.message) ? err.message : String(err || 'unknown socket error');
            diagConsoleEl.textContent = diagConsoleEl.textContent + '\n[' + new Date().toISOString() + '] [ERROR] Socket connect_error: ' + reason;
            diagConsoleEl.scrollTop = diagConsoleEl.scrollHeight;
          }
        });

        socket.on('diagnostic-log', function (payload) {
          if (!diagConsoleEl) return;
          if (payload && payload.line) {
            diagConsoleEl.textContent = diagConsoleEl.textContent + '\n' + payload.line;
            diagConsoleEl.scrollTop = diagConsoleEl.scrollHeight;
          }
        });

        socket.on('diagnostic-snapshot', function (snapshot) {
          renderDiagnostics(snapshot);
        });
      }

      async function pollDiagnostics() {
        if (pollInFlight) return;
        pollInFlight = true;

        try {
          var controller = new AbortController();
          var timeoutId = setTimeout(function () { controller.abort(); }, 2500);

          var response = await fetch(getStatusUrl() + '?t=' + Date.now(), {
            cache: 'no-store',
            headers: { 'Accept': 'application/json' },
            signal: controller.signal
          });

          clearTimeout(timeoutId);

          if (!response.ok) {
            throw new Error('HTTP ' + response.status);
          }

          var data = await response.json();
          renderDiagnostics(data);
          lastSuccessfulPollAt = Date.now();
          refreshLastPollClock();
        } catch (err) {
          var message = (err && err.message) ? err.message : String(err || 'unknown error');
          if (diagStatusTextEl) {
            diagStatusTextEl.textContent = tr('diagReadError') + message;
          }

          if (diagConsoleEl) {
            var now = new Date().toISOString();
            diagConsoleEl.textContent = diagConsoleEl.textContent + '\n[' + now + '] [ERROR] Polling /status failed: ' + message;
            diagConsoleEl.scrollTop = diagConsoleEl.scrollHeight;
          }
        } finally {
          pollInFlight = false;
        }
      }

      if (window.__INITIAL_DIAGNOSTICS__) {
        renderDiagnostics(window.__INITIAL_DIAGNOSTICS__);
      }

      updateWizardProgress();

      bindSocket();

      pollDiagnostics();
      setInterval(pollDiagnostics, 1000);
      setInterval(refreshElapsedClock, 1000);
      setInterval(refreshLastPollClock, 1000);

      async function handleTransportSelection(transport) {
        if (transport === 'usb') {
          activateUsbFlow();
        } else {
          activateWifiFlow();
        }

        try {
          var response = await postJson('/wizard/transport', { transport: transport });
          var data = await response.json();
          if (!response.ok || !data.success) {
            throw new Error(data.error || 'Transport selection failed.');
          }
        } catch (err) {
          if (statusEl) {
            statusEl.style.color = '#fca5a5';
            statusEl.textContent = (err && err.message) || 'Transport selection failed.';
          }
        }
      }

      async function handlePairingMethodSelection(method) {
        if (method === 'qr') {
          activateQrFlow();
        } else {
          activateManualFlow();
        }

        try {
          var response = await postJson('/wizard/pairing-method', { method: method });
          var data = await response.json();
          if (!response.ok || !data.success) {
            throw new Error(data.error || 'Pairing method selection failed.');
          }
        } catch (err) {
          if (statusEl) {
            statusEl.style.color = '#fca5a5';
            statusEl.textContent = (err && err.message) || 'Pairing method selection failed.';
          }
        }
      }

      async function handleManualPairSubmit() {
        var pairingPayload = {
          pairingIp: (document.getElementById('pairingIp') || {}).value || '',
          pairingPort: (document.getElementById('pairingPort') || {}).value || '',
          pairingCode: (document.getElementById('pairingCode') || {}).value || ''
        };

        try {
          var response = await postJson('/wizard/manual-pair', pairingPayload);
          var data = await response.json();
          if (!response.ok || !data.success) {
            throw new Error(data.error || 'Manual pairing values rejected.');
          }

          if (statusEl) {
            statusEl.style.color = '#86efac';
            statusEl.textContent = 'Dane ręczne parowania przyjęte.';
          }
        } catch (err) {
          if (statusEl) {
            statusEl.style.color = '#fca5a5';
            statusEl.textContent = (err && err.message) || 'Manual pairing submit failed.';
          }
        }
      }

      async function handleConnectSubmit() {
        var payload = {
          connectIp: (document.getElementById('connectIp') || {}).value || '',
          connectPort: (document.getElementById('connectPort') || {}).value || ''
        };

        try {
          var response = await postJson('/wizard/connect', payload);
          var data = await response.json();
          if (!response.ok || !data.success) {
            throw new Error(data.error || 'Nie udało się zapisać danych connect.');
          }

          if (statusEl) {
            statusEl.style.color = '#86efac';
            statusEl.textContent = 'Dane connect przyjęte. Kontynuuję uruchamianie...';
          }
        } catch (err) {
          if (statusEl) {
            statusEl.style.color = '#fca5a5';
            statusEl.textContent = (err && err.message) || tr('manualSaveError');
          }
        }
      }

      window.__wizardSelectTransport = function (transport) {
        handleTransportSelection(transport);
      };
      window.__wizardConfirmUsb = function () {
        handleTransportSelection('usb');
      };
      window.__wizardSelectPairingMethod = function (method) {
        handlePairingMethodSelection(method);
      };
      window.__wizardSubmitManualPair = function () {
        handleManualPairSubmit();
      };
      window.__wizardSubmitConnect = function () {
        handleConnectSubmit();
      };

      if (chooseUsbBtn) chooseUsbBtn.addEventListener('click', function () { handleTransportSelection('usb'); });
      if (chooseWifiBtn) chooseWifiBtn.addEventListener('click', function () { handleTransportSelection('wifi'); });
      if (confirmUsbBtn) confirmUsbBtn.addEventListener('click', function () { handleTransportSelection('usb'); });
      if (chooseQrBtn) chooseQrBtn.addEventListener('click', function () { handlePairingMethodSelection('qr'); });
      if (chooseManualBtn) chooseManualBtn.addEventListener('click', function () { handlePairingMethodSelection('manual'); });
      if (submitManualPairBtn) submitManualPairBtn.addEventListener('click', function () { handleManualPairSubmit(); });
      if (submitBtn) submitBtn.addEventListener('click', function () { handleConnectSubmit(); });
    </script>
  </body>
</html>`;

        res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
        res.end(htmlContent);
        return;
      }

      if (req.method === 'POST' && pathname === '/wizard/transport') {
        try {
          const parsed = await parseJsonBody(req);
          const transport = String(parsed.transport || '').trim().toLowerCase();
          if (transport !== 'usb' && transport !== 'wifi') {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Niepoprawny transport.' }));
            return;
          }

          selectedTransport = transport as TransportChoice;
          transportResolve?.(selectedTransport);
          pushDiagnostic('info', `Wizard transport selected: ${selectedTransport}`);
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true }));
          return;
        } catch {
          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: 'Niepoprawny JSON.' }));
          return;
        }
      }

      if (req.method === 'POST' && pathname === '/wizard/pairing-method') {
        try {
          const parsed = await parseJsonBody(req);
          const method = String(parsed.method || '').trim().toLowerCase();
          if (method !== 'qr' && method !== 'manual' && method !== 'skip') {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Niepoprawna metoda parowania.' }));
            return;
          }

          selectedPairingMethod = method as PairingMethodChoice;
          methodResolve?.(selectedPairingMethod);
          pushDiagnostic('info', `Wizard pairing method selected: ${selectedPairingMethod}`);
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true }));
          return;
        } catch {
          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: 'Niepoprawny JSON.' }));
          return;
        }
      }

      if (req.method === 'POST' && pathname === '/wizard/manual-pair') {
        try {
          const parsed = await parseJsonBody(req);
          const pairingIp = String(parsed.pairingIp || '').trim();
          const pairingPort = String(parsed.pairingPort || '').trim();
          const pairingCode = String(parsed.pairingCode || '').trim();
          const pairingAddress = composeAddress(pairingIp, pairingPort);

          if (!pairingAddress || !pairingCode) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Podaj IP, PORT i KOD parowania.' }));
            return;
          }

          manualPairResolve?.({
            pairingAddress,
            pairingCode
          });

          pushDiagnostic('info', `Manual pairing data submitted: ${pairingAddress}`);
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true }));
          return;
        } catch {
          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: 'Niepoprawny JSON.' }));
          return;
        }
      }

      if (req.method === 'POST' && pathname === '/wizard/connect') {
        try {
          const parsed = await parseJsonBody(req);
          const connectIp = String(parsed.connectIp || '').trim();
          const connectPort = String(parsed.connectPort || '').trim();
          const connectAddress = composeAddress(connectIp, connectPort);

          if (!connectIp || !connectPort) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Podaj końcowe Connect IP i Connect PORT.' }));
            return;
          }

          const portAsNumber = Number(connectPort);
          if (!Number.isInteger(portAsNumber) || portAsNumber < 1 || portAsNumber > 65535) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Connect PORT musi być liczbą z zakresu 1-65535.' }));
            return;
          }

          connectResolve?.({
            connectAddress
          });

          pushDiagnostic('info', `Connect endpoint submitted from wizard: ${connectAddress || '-'}`);
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true }));
          return;
        } catch {
          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: 'Niepoprawny JSON.' }));
          return;
        }
      }

      if (req.method === 'POST' && pathname === '/wizard/usb-connect') {
        try {
          usbConnectRequests += 1;
          usbConnectResolve?.(usbConnectRequests);
          pushDiagnostic('info', 'USB connect requested from wizard.');
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true }));
          return;
        } catch {
          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: 'Nie udało się uruchomić kroku USB connect.' }));
          return;
        }
      }

      if (req.method === 'GET' && (pathname === '/status' || pathname === '/status/')) {
        res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' });
        res.end(JSON.stringify(getDiagnosticsSnapshot()));
        return;
      }

      res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
      res.end('Not found');
    });

    socketServer = new SocketIOServer(setupServer, {
      path: '/socket.io',
      transports: ['websocket'],
      cors: {
        origin: '*'
      }
    });

    socketServer.on('connection', (socket) => {
      socket.emit('diagnostic-snapshot', getDiagnosticsSnapshot());
      if (diagnosticsLog.length > 0) {
        for (const line of diagnosticsLog) {
          socket.emit('diagnostic-log', { line, ts: Date.now() });
        }
      }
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
      pushDiagnostic('info', `Opened startup WiFi setup in browser: ${setupUrl}`);
    } else {
      pushDiagnostic('warn', `Could not auto-open browser. Open manually: ${setupUrl}`);
    }

    updateSetupStatus('waiting-choice', 'info', `Czekam na wybór transportu (USB/WiFi), timeout: ${Math.round(setupTimeoutMs / 1000)}s.`);

    const setupDeadline = Date.now() + setupTimeoutMs;
    const remainingMs = (): number => Math.max(0, setupDeadline - Date.now());

    const waitForTimeout = <T>(ms: number, fallback: T): Promise<T> =>
      new Promise((resolve) => {
        setTimeout(() => resolve(fallback), ms);
      });

    const transportChoice = await Promise.race([
      transportPromise,
      waitForTimeout<TransportChoice | 'timeout'>(remainingMs(), 'timeout')
    ]);

    if (transportChoice === 'timeout') {
      updateSetupStatus('timeout', 'warn', `Setup timed out after ${Math.round(setupTimeoutMs / 1000)}s while waiting for transport choice.`);
      socketServer?.close();
      setupServer.close();
      return null;
    }

    if (transportChoice === 'usb') {
      updateSetupStatus('waiting-connect-endpoint', 'info', 'Krok 2 (USB): Podłącz telefon przewodem i kliknij przycisk Connect.');
      let lastHandledUsbRequest = 0;
      let usbAttempt = 0;

      while (remainingMs() > 0) {
        const usbConfirmed = await waitForUsbConnectRequest(lastHandledUsbRequest, remainingMs());

        if (usbConfirmed === 'timeout') {
          break;
        }

        lastHandledUsbRequest = usbConfirmed;
        usbAttempt += 1;

        updateSetupStatus('pairing', 'info', `Próba USB #${usbAttempt}: Wykonuję komendy ADB dla połączenia USB...`);
        pushDiagnostic('info', `USB retry #${usbAttempt}: uruchamiam adb start-server.`);
        const startServerResult = await adbClient.startServer();
        if (!startServerResult.success) {
          updateSetupStatus('waiting-connect-endpoint', 'warn', `Próba USB #${usbAttempt}: ADB start-server failed: ${startServerResult.error || 'unknown error'}. Popraw problem i kliknij Connect ponownie.`);
          continue;
        }

        pushDiagnostic('info', `USB retry #${usbAttempt}: przełączam transport adb usb.`);
        const forceUsbResult = await adbClient.forceUsbMode();
        if (!forceUsbResult.success) {
          updateSetupStatus('waiting-connect-endpoint', 'warn', `Próba USB #${usbAttempt}: ADB usb failed: ${forceUsbResult.error || 'unknown error'}. Kliknij Connect ponownie.`);
          continue;
        }

        pushDiagnostic('info', `USB retry #${usbAttempt}: czekam na urządzenie (adb wait-for-device)...`);
        const waitForDeviceResult = await adbClient.waitForDevice(Math.min(60000, remainingMs()));
        if (!waitForDeviceResult.success) {
          updateSetupStatus('waiting-connect-endpoint', 'warn', `Próba USB #${usbAttempt}: USB wait-for-device failed: ${waitForDeviceResult.error || 'unknown error'}. Kliknij Connect ponownie.`);
          continue;
        }

        const connected = await adbClient.getConnectedDevice();
        if (!connected) {
          updateSetupStatus('waiting-connect-endpoint', 'warn', `Próba USB #${usbAttempt}: ADB nie wykrył aktywnego urządzenia USB po wait-for-device. Kliknij Connect ponownie.`);
          continue;
        }

        adbClient.setDevice(connected.serial);
        updateSetupStatus('completed', 'info', `Połączenie USB gotowe: ${connected.serial}${connected.model ? ` (${connected.model})` : ''}.`);

        await new Promise((resolve) => setTimeout(resolve, 700));
        socketServer?.close();
        setupServer.close();
        return null;
      }

      updateSetupStatus('timeout', 'warn', 'Nie potwierdzono kroku USB Connect w czasie setupu.');
      socketServer?.close();
      setupServer.close();
      return null;
    }

    updateSetupStatus('waiting-pairing-method', 'info', 'Wybrano WiFi. Czekam na metodę parowania (QR / ręczna / pomiń).');

    const pairingMethod = await Promise.race([
      methodPromise,
      waitForTimeout<PairingMethodChoice | 'timeout'>(remainingMs(), 'timeout')
    ]);

    if (pairingMethod === 'timeout') {
      updateSetupStatus('timeout', 'warn', `Setup timed out after ${Math.round(setupTimeoutMs / 1000)}s while waiting for pairing method.`);
      socketServer?.close();
      setupServer.close();
      return null;
    }

    let pairingAddress: string | undefined;
    let pairingCode: string | undefined;

    if (pairingMethod === 'skip') {
      updateSetupStatus('pairing', 'info', 'Wybrano pominięcie parowania. Zakładam, że urządzenie jest już sparowane.');
      pushDiagnostic('info', 'Pairing step skipped by user. Waiting for final connect endpoint in step 4.');
    } else if (pairingMethod === 'qr') {
      const pairingDiscoveryTimeoutMs = Math.min(120000, remainingMs());
      updateSetupStatus('discovering-pairing-endpoint', 'info', `Skanuję mDNS dla usługi QR: ${qrPayload.serviceName}`);

      const pairingEndpoint = await adbClient.discoverWifiPairingEndpointByServiceName(
        qrPayload.serviceName,
        pairingDiscoveryTimeoutMs,
        1000
      );

      if (!pairingEndpoint) {
        updateSetupStatus('error', 'warn', 'Nie wykryto endpointu parowania QR w czasie oczekiwania.');
        socketServer?.close();
        setupServer.close();
        return null;
      }

      pairingAddress = pairingEndpoint;
      pairingCode = qrPayload.password;
      updateSetupStatus('pairing', 'info', `Wykryto endpoint parowania: ${pairingEndpoint}. Uruchamiam adb pair...`);
      const pairResult = await adbClient.pairWifi(pairingEndpoint, qrPayload.password);

      if (!pairResult.success) {
        updateSetupStatus('error', 'warn', `QR pairing failed: ${pairResult.error || 'unknown error'}`);
        socketServer?.close();
        setupServer.close();
        return null;
      }

      pushDiagnostic('info', `QR pairing successful: ${pairResult.output || 'OK'}`);
    } else {
      updateSetupStatus('pairing', 'info', 'Wybrano ręczne parowanie. Czekam na IP/PORT/KOD.');

      const manualPairConfig = await Promise.race([
        manualPairPromise,
        waitForTimeout<StartupWifiConfig | null>(remainingMs(), null)
      ]);

      if (!manualPairConfig || !manualPairConfig.pairingAddress || !manualPairConfig.pairingCode) {
        updateSetupStatus('timeout', 'warn', 'Nie podano danych ręcznego parowania w czasie oczekiwania.');
        socketServer?.close();
        setupServer.close();
        return null;
      }

      pairingAddress = manualPairConfig.pairingAddress;
      pairingCode = manualPairConfig.pairingCode;

      const pairResult = await adbClient.pairWifi(pairingAddress, pairingCode);
      if (!pairResult.success) {
        updateSetupStatus('error', 'warn', `Manual pairing failed: ${pairResult.error || 'unknown error'}`);
        socketServer?.close();
        setupServer.close();
        return null;
      }

      pushDiagnostic('info', `Manual pairing successful: ${pairResult.output || 'OK'}`);
    }

    if (pairingAddress) {
      const host = extractHost(pairingAddress);
      updateSetupStatus('discovering-connect-endpoint', 'info', `Szukam endpointu _adb-tls-connect dla hosta ${host} (retry do 15s)...`);
      suggestedConnectAddress = (await discoverConnectEndpointWithRetry(adbClient, host, 15000, 1000)) || undefined;
      if (suggestedConnectAddress) {
        pushDiagnostic('info', `Suggested connect endpoint: ${suggestedConnectAddress}`);
      } else {
        pushDiagnostic('warn', 'Nie udało się automatycznie wykryć endpointu connect. Wpisz ręcznie IP/PORT w kroku 4.');
      }
    }

    highlightConnectManual = true;
    updateSetupStatus('waiting-connect-endpoint', 'info', 'Step 4: Podaj końcowe IP/PORT połączenia i zatwierdź przyciskiem.');

    const connectWindowMs = Math.max(0, remainingMs());
    const connectConfig = await Promise.race([
      connectPromise,
      waitForTimeout<StartupWifiConfig | null>(connectWindowMs, null)
    ]);

    let connectAddress = connectConfig?.connectAddress;
    if (!connectAddress) {
      updateSetupStatus('timeout', 'warn', 'Nie podano końcowego Connect IP/PORT w czasie setupu.');
      socketServer?.close();
      setupServer.close();
      return null;
    }

    highlightConnectManual = false;
    updateSetupStatus('completed', 'info', 'Wizard setup completed. Kontynuuję uruchamianie serwera MCP.');

    await new Promise((resolve) => setTimeout(resolve, 700));

    const finalConfig: StartupWifiConfig = {
      pairingAddress,
      pairingCode,
      connectAddress,
      alreadyPaired: true
    };

    socketServer?.close();
    setupServer.close();
    return finalConfig;
  } catch (error: unknown) {
    const err = error as { message?: string };
    console.error(`[ERROR] QR pairing setup failed: ${err.message || 'unknown error'}`);
    return null;
  } finally {
    terminalMirrorSink = previousTerminalMirrorSink;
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
    const pairingHost = pairingAddress ? extractHost(pairingAddress) : undefined;

    if (pairingAddress && pairingCode && !startupWifi.alreadyPaired) {
      console.error(`[INFO] Pairing device via WiFi: ${pairingAddress}`);
      const pairResult = await adb.pairWifi(pairingAddress, pairingCode);

      if (pairResult.success) {
        console.error(`[INFO] Pairing successful: ${pairResult.output || 'OK'}`);

        if (!connectAddress) {
          const host = extractHost(pairingAddress);
          const discovered = await discoverConnectEndpointWithRetry(adb, host, 15000, 1000);

          if (discovered) {
            connectAddress = discovered;
            console.error(`[INFO] Auto-discovered connect endpoint: ${connectAddress}`);
          } else {
            console.error('[WARN] Could not auto-discover connect endpoint after pairing (retry timeout reached).');
          }
        }
      } else {
        console.error(`[WARN] Pairing failed: ${pairResult.error || 'unknown error'}`);
      }
    }

    if (!connectAddress && pairingHost) {
      const discovered = await discoverConnectEndpointWithRetry(adb, pairingHost, 10000, 1000);

      if (discovered) {
        connectAddress = discovered;
        console.error(`[INFO] Connect endpoint resolved after retry: ${connectAddress}`);
      } else {
        const scanned = await scanKnownConnectPorts(adb, pairingHost, pairingAddress);
        if (scanned) {
          connectAddress = scanned;
          console.error(`[INFO] Connect endpoint resolved by known-port scan: ${connectAddress}`);
        } else {
          console.error('[WARN] Known-port scan did not find a working connect endpoint.');
        }
      }
    }

    if (connectAddress) {
      console.error(`[INFO] Attempting to connect to device via WiFi: ${connectAddress}`);
      const connectResult = await adb.connectWifi(connectAddress);

      if (connectResult.success) {
        console.error(`[INFO] WiFi connection established: ${connectResult.output}`);
        const validated = await validateConnectedDeviceState(adb, connectAddress);
        if (validated) {
          return;
        }

        console.error('[WARN] Post-connect validation failed; will continue with USB fallback checks.');
      }

      console.error(`[WARN] WiFi connection failed: ${connectResult.error}`);
      console.error('[INFO] Falling back to USB connection...');
    } else if (pairingAddress && pairingCode) {
      console.error('[WARN] Device paired, but connect endpoint was not discovered.');
      console.error('[INFO] Fill Connect IP/Port in startup setup to complete WiFi connection.');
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
  console.error('\n[INFO] Available tools (name — what it does):');
  const availableTools = listTools();
  const normalizedTools = availableTools
    .map((tool) => ({
    name: tool.name,
    description: (tool.description || '').replace(/\s+/g, ' ').trim()
    }))
    .sort((a, b) => a.name.localeCompare(b.name));

  const wrapText = (text: string, width: number): string[] => {
    if (width <= 0) return [text];
    const words = text.split(' ');
    const lines: string[] = [];
    let currentLine = '';

    for (const word of words) {
      if (!word) continue;

      if (!currentLine) {
        if (word.length <= width) {
          currentLine = word;
        } else {
          for (let i = 0; i < word.length; i += width) {
            lines.push(word.slice(i, i + width));
          }
        }
        continue;
      }

      if ((currentLine.length + 1 + word.length) <= width) {
        currentLine += ` ${word}`;
      } else {
        lines.push(currentLine);
        if (word.length <= width) {
          currentLine = word;
        } else {
          for (let i = 0; i < word.length; i += width) {
            lines.push(word.slice(i, i + width));
          }
          currentLine = '';
        }
      }
    }

    if (currentLine) {
      lines.push(currentLine);
    }

    return lines.length ? lines : [''];
  };

  // VS Code / MCP logs often prepend each stderr line with a timestamp + metadata.
  // Reserve extra width so table rows do not soft-wrap and "break" the alignment.
  const terminalWidth = process.stderr.columns || 120;
  const prefixSafetyMargin = Number.parseInt(process.env.MCP_LOG_PREFIX_WIDTH ?? '', 10);
  const reservedPrefix = Number.isFinite(prefixSafetyMargin)
    ? Math.min(80, Math.max(0, prefixSafetyMargin))
    : 42;

  const effectiveWidth = Math.max(64, terminalWidth - reservedPrefix);
  const tableWidth = Math.max(58, Math.min(96, effectiveWidth - 2));

  const longestToolName = Math.max(4, ...normalizedTools.map((tool) => tool.name.length));
  const nameWidth = Math.min(32, Math.max(18, longestToolName));
  const descWidth = Math.max(30, tableWidth - nameWidth - 3);

  const headerName = 'Tool'.padEnd(nameWidth, ' ');
  const headerDesc = 'Description'.padEnd(descWidth, ' ');
  const separator = `${'-'.repeat(nameWidth)}+${'-'.repeat(descWidth)}`;

  console.error(`  ${headerName}|${headerDesc}`);
  console.error(`  ${separator}`);

  for (const tool of normalizedTools) {
    const wrappedDescription = wrapText(tool.description, descWidth);
    wrappedDescription.forEach((line, index) => {
      const nameColumn = index === 0
        ? tool.name.slice(0, nameWidth).padEnd(nameWidth, ' ')
        : ''.padEnd(nameWidth, ' ');
      console.error(`  ${nameColumn}|${line.padEnd(descWidth, ' ')}`);
    });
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
