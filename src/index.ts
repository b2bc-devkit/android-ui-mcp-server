#!/usr/bin/env node

/**
 * Android MCP Server - Main Entry Point
 *
 * This server provides MCP (Model Context Protocol) tools for Android device
 * automation using ADB and UIAutomator2.
 */

import { spawn } from 'node:child_process';
import { existsSync, promises as fs, readFileSync, writeFileSync } from 'node:fs';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as http from 'node:http';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Server } from '@modelcontextprotocol/sdk/server/index.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import {
  CallToolRequestSchema,
  ErrorCode,
  ListToolsRequestSchema,
  McpError,
} from '@modelcontextprotocol/sdk/types.js';
import QRCode from 'qrcode';
import { Server as SocketIOServer } from 'socket.io';
import { type WebSocket, WebSocketServer } from 'ws';
import { type AdbClient, getAdbClient, isEmulatorByMetadata } from './adb/adbClient.js';
import { type DownloadProgressCallback, downloadAndInstallAdb } from './adb/adbDownloader.js';
import {
  createAvd,
  deleteAvd,
  installSystemImage,
  listAvds,
  listDevices,
  listSystemImages,
  renameAvd,
  startAvd,
  stopAvd,
} from './emulator/emulatorManager.js';
import { PlaywrightController } from './playwright/controller.js';
import { type LivePreviewTouchInput, scrcpySessionManager } from './scrcpy/scrcpyManager.js';
import {
  applySetupClients,
  buildInstalledAppServerSpec,
  detectSetupClients,
} from './setup/index.js';
import {
  executeTool,
  getToolDefinitions,
  listTools,
  setToolActivityReporter,
  type ToolActivityEvent,
} from './tools/registry.js';
import { setToolProgressReporter } from './tools/toolProgress.js';

const ADB_TLS_PAIRING_SUFFIX_RE = /\._adb-tls-pairing\._tcp\.?$/i;
const LOCAL_SUFFIX_RE = /\.local\.?$/i;
const TRAILING_DOT_RE = /\.$/;
const SPLIT_CRLF_RE = /\r?\n/;
const IP_PORT_PREFIX_RE = /^\d+\.\d+\.\d+\.\d+:/;
const LEADING_SLASHES_RE = /^\/+/;
const EMULATOR_START_ROUTE_RE = /^\/emulators\/([^/]+)\/start$/;
const EMULATOR_STOP_ROUTE_RE = /^\/emulators\/([^/]+)\/stop$/;
const EMULATOR_RENAME_ROUTE_RE = /^\/emulators\/([^/]+)\/rename$/;
const EMULATOR_DELETE_ROUTE_RE = /^\/emulators\/([^/]+)$/;
const EMULATOR_IMAGES_INSTALL_ROUTE_RE = /^\/emulators\/images\/install$/;
const TOOL_DOCS_ROUTE_RE = /^\/tools\/([a-zA-Z0-9_]+)\/docs$/;
const AVD_NAME_VALIDATION_RE = /^[A-Za-z0-9_.-]+$/;
const NON_ALPHA_RE = /[^a-z]/g;

// When the server is spawned by the Electron launcher (ANDROID_MCP_SERVER_RUNNING=1),
// the launcher is responsible for opening windows — auto-opening the UI here would
// cause duplicate windows. Disable auto-UI in that case.
// When the server is launched by an AI agent (ELECTRON_RUN_AS_NODE=1, no
// ANDROID_MCP_SERVER_RUNNING), the server SHOULD auto-open the Electron UI.
const disableAutoUiFlag = process.env.ANDROID_MCP_DISABLE_AUTO_UI?.trim().toLowerCase();
const explicitlyEnabledAutoUi =
  disableAutoUiFlag === 'false' ||
  disableAutoUiFlag === '0' ||
  disableAutoUiFlag === 'no' ||
  disableAutoUiFlag === 'off';
if (process.env.ANDROID_MCP_SERVER_RUNNING === '1' && !explicitlyEnabledAutoUi) {
  process.env.ANDROID_MCP_DISABLE_AUTO_UI = '1';
}

// Server metadata
const SERVER_NAME = 'Android UI MCP Server';
const SERVER_VERSION = '1.0.0';
const CURRENT_FILE_PATH = fileURLToPath(import.meta.url);
const PROJECT_ROOT = path.resolve(path.dirname(CURRENT_FILE_PATH), '..');
const UI_DIST_DIR = path.resolve(PROJECT_ROOT, 'ui', 'dist');
// The admin dashboard binds to an OS-assigned (random) port each startup, so
// external tools (e.g. scripts/showServer.mjs / "MCP: Show Server" task)
// that want to find an already-running instance's dashboard URL can't guess
// the port - it's published here instead, and re-written on every startup.
const DASHBOARD_PORT_FILE = path.join(os.tmpdir(), 'android-ui-mcp-server.dashboard-port');

let terminalMirrorSink: ((line: string) => void) | null = null;
const originalConsoleError = console.error.bind(console);

/** Reference to the TCP MCP bridge server (if running), for graceful shutdown. */
let tcpServerRef: net.Server | null = null;
const originalConsoleLog = console.log.bind(console);

/** Represents an active device setup session (USB or WiFi) tracked by the admin UI. */
interface SetupActiveSession {
  id: string;
  transport: 'usb' | 'wifi';
  state: 'connected' | 'pending';
  source?: 'wizard' | 'detected';
  label: string;
  serial?: string;
  endpoint?: string;
  online?: boolean;
  disconnectedManually?: boolean;
  /** Device model name (from adb devices -l). */
  model?: string;
  /** Device product code (from adb devices -l). */
  product?: string;
  /** Device transport id (from adb devices -l). */
  device?: string;
  /** Path to the ADB executable used for this session. */
  adbPath?: string;
  /** Whether the device is an Android emulator (detected via serial/metadata/getprop). */
  isEmulator?: boolean;
}

/** Record of a single tool invocation, stored in the realtime tool's history. */
interface ToolInvocationRecord {
  invocationId: number;
  agentId?: string;
  agentLabel?: string;
  startedAt: number;
  endedAt: number;
  elapsedMs: number;
  success: boolean;
  requestArgs?: Record<string, unknown>;
  result?: object;
}

/** Realtime state of a single tool, tracked for the admin dashboard. */
interface RealtimeToolState {
  name: string;
  description: string;
  activeInvocations: number;
  inUse: boolean;
  lastStartedAt?: number;
  lastFinishedAt?: number;
  lastRequestArgs?: Record<string, unknown>;
  lastResult?: object;
  invocationHistory: ToolInvocationRecord[];
}

/** Realtime state of a single agent, tracked for the admin dashboard. */
interface RealtimeAgentState {
  id: string;
  label: string;
  activeInvocations: number;
  activeTools: string[];
  inUse: boolean;
  lastSeenAt: number;
}

/** Snapshot of a tool's progress (for file transfers, installs, etc.). */
interface ToolProgressSnapshot {
  invocationId: number;
  toolName: string;
  stage: string;
  transferredBytes: number;
  totalBytes: number;
  startedAt: number;
  completedAt?: number;
  requestArgs?: Record<string, unknown>;
  responseResult?: Record<string, unknown>;
}

let startupSessionReporter: ((sessions: SetupActiveSession[]) => void) | null = null;
let diagnosticsSnapshotBroadcaster: (() => void) | null = null;
let diagnosticsSnapshotBroadcasterImmediate: (() => void) | null = null;

const DEFAULT_AGENT_ID = 'external-ai-agent';
const DEFAULT_AGENT_LABEL = 'External AI Agent';

const realtimeTools = new Map<string, RealtimeToolState>();
const realtimeAgents = new Map<string, RealtimeAgentState>();
const agentSockets = new Map<string, net.Socket[]>();
const toolProgressMap = new Map<number, ToolProgressSnapshot>();
const toolProgressCleanupTimers = new Map<number, NodeJS.Timeout>();
const invocationArgsMap = new Map<number, Record<string, unknown>>();
const TOOL_PROGRESS_RETENTION_MS = 300000; // 5 minutes — entries stay visible
// (collapsed) in the UI after the 15s countdown expires, so the tool call
// history remains browsable. The UI handles the countdown + collapse logic.

function getToolProgressSnapshot(): ToolProgressSnapshot[] {
  return Array.from(toolProgressMap.values());
}

function normalizeToolName(name: string): string {
  return String(name || '').trim();
}

function ensureRealtimeTool(name: string, description?: string): RealtimeToolState {
  const normalizedName = normalizeToolName(name);
  const existing = realtimeTools.get(normalizedName);
  if (existing) {
    if (description && !existing.description) {
      existing.description = description;
    }
    return existing;
  }

  const state: RealtimeToolState = {
    name: normalizedName,
    description: description || '',
    activeInvocations: 0,
    inUse: false,
    invocationHistory: [],
  };
  realtimeTools.set(normalizedName, state);
  return state;
}

function ensureRealtimeAgent(agentId?: string, agentLabel?: string): RealtimeAgentState {
  const id = String(agentId || DEFAULT_AGENT_ID).trim() || DEFAULT_AGENT_ID;
  const label = String(agentLabel || DEFAULT_AGENT_LABEL).trim() || DEFAULT_AGENT_LABEL;

  const existing = realtimeAgents.get(id);
  if (existing) {
    if (agentLabel && existing.label !== label) {
      existing.label = label;
    }
    return existing;
  }

  const state: RealtimeAgentState = {
    id,
    label,
    activeInvocations: 0,
    activeTools: [],
    inUse: false,
    lastSeenAt: Date.now(),
  };

  realtimeAgents.set(id, state);
  return state;
}

function getRealtimeToolsSnapshot(): RealtimeToolState[] {
  return Array.from(realtimeTools.values())
    .map((tool) => ({
      name: tool.name,
      description: tool.description,
      activeInvocations: tool.activeInvocations,
      inUse: tool.activeInvocations > 0,
      lastStartedAt: tool.lastStartedAt,
      lastFinishedAt: tool.lastFinishedAt,
      lastRequestArgs: tool.lastRequestArgs,
      lastResult: tool.lastResult,
      invocationHistory: [...tool.invocationHistory],
    }))
    .sort((a, b) => a.name.localeCompare(b.name));
}

function getRealtimeAgentsSnapshot(): RealtimeAgentState[] {
  return Array.from(realtimeAgents.values())
    .map((agent) => ({
      id: agent.id,
      label: agent.label,
      activeInvocations: agent.activeInvocations,
      activeTools: [...agent.activeTools].sort((a, b) => a.localeCompare(b)),
      inUse: agent.activeInvocations > 0,
      lastSeenAt: agent.lastSeenAt,
    }))
    .sort((a, b) => {
      if (a.inUse !== b.inUse) return a.inUse ? -1 : 1;
      return b.lastSeenAt - a.lastSeenAt;
    });
}

/**
 * Updates the realtime tool/agent state maps based on a tool activity event.
 * Handles start (increment counters, store args) and end (decrement, record
 * history, schedule progress cleanup) phases.
 * @param event - The tool activity event (start or end).
 */
function updateRealtimeUsage(event: ToolActivityEvent): void {
  const tool = ensureRealtimeTool(event.name);
  const agent = ensureRealtimeAgent(event.agentId, event.agentLabel);

  if (event.phase === 'start') {
    tool.activeInvocations += 1;
    tool.inUse = true;
    tool.lastStartedAt = event.startedAt;

    agent.activeInvocations += 1;
    agent.lastSeenAt = event.startedAt;
    agent.inUse = true;

    if (!agent.activeTools.includes(event.name)) {
      agent.activeTools.push(event.name);
    }

    if (event.args) {
      invocationArgsMap.set(event.invocationId, event.args);
    }

    diagnosticsSnapshotBroadcasterImmediate?.();
    return;
  }

  tool.activeInvocations = Math.max(0, tool.activeInvocations - 1);
  tool.inUse = tool.activeInvocations > 0;
  tool.lastFinishedAt = event.endedAt ?? Date.now();

  if (event.result) {
    tool.lastResult = event.result;
  }

  // Clear any lingering progress for this invocation when the tool finishes
  const existingProgress = toolProgressMap.get(event.invocationId);
  const storedArgs = invocationArgsMap.get(event.invocationId);
  invocationArgsMap.delete(event.invocationId);

  if (storedArgs) {
    tool.lastRequestArgs = storedArgs;
  }

  const historyRecord: ToolInvocationRecord = {
    invocationId: event.invocationId,
    agentId: event.agentId,
    agentLabel: event.agentLabel,
    startedAt: event.startedAt,
    endedAt: event.endedAt ?? Date.now(),
    elapsedMs: event.elapsedMs ?? 0,
    success: event.success ?? true,
    requestArgs: storedArgs,
    result: event.result,
  };
  tool.invocationHistory = [historyRecord, ...tool.invocationHistory].slice(0, 10);

  agent.activeInvocations = Math.max(0, agent.activeInvocations - 1);
  agent.lastSeenAt = event.endedAt ?? Date.now();
  agent.inUse = agent.activeInvocations > 0;

  if (!agent.inUse) {
    agent.activeTools = [];
  }

  let responseResult: Record<string, unknown> | undefined;
  if (event.result) {
    try {
      const resultStr = JSON.stringify(event.result);
      responseResult =
        resultStr.length <= 50000
          ? (event.result as Record<string, unknown>)
          : { _truncated: true, size: resultStr.length };
    } catch {
      responseResult = { _error: 'not serializable' };
    }
  }

  const completedAt = Date.now();
  toolProgressMap.set(event.invocationId, {
    invocationId: event.invocationId,
    toolName: event.name,
    stage: 'completed',
    transferredBytes: existingProgress?.totalBytes ?? existingProgress?.transferredBytes ?? 0,
    totalBytes: existingProgress?.totalBytes ?? existingProgress?.transferredBytes ?? 0,
    startedAt: event.startedAt,
    completedAt,
    requestArgs: storedArgs,
    responseResult,
  });

  const previousCleanupTimer = toolProgressCleanupTimers.get(event.invocationId);
  if (previousCleanupTimer) {
    clearTimeout(previousCleanupTimer);
  }
  const cleanupTimer = setTimeout(() => {
    toolProgressMap.delete(event.invocationId);
    toolProgressCleanupTimers.delete(event.invocationId);
    diagnosticsSnapshotBroadcasterImmediate?.();
  }, TOOL_PROGRESS_RETENTION_MS);
  toolProgressCleanupTimers.set(event.invocationId, cleanupTimer);

  diagnosticsSnapshotBroadcasterImmediate?.();
}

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

console.log = (...args: unknown[]): void => {
  originalConsoleLog(...args);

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

/** WiFi connection/pairing configuration gathered at startup. */
interface StartupWifiConfig {
  connectAddress?: string;
  pairingAddress?: string;
  pairingCode?: string;
  alreadyPaired?: boolean;
}

/** Runtime info about the ADB installation (installed flag, version, message, path, pid, host, port). */
interface AdbRuntimeInfo {
  installed: boolean;
  version?: string;
  message?: string;
  /** Resolved filesystem path to the `adb` binary (or bare name if PATH-only). */
  path?: string;
  /** OS process ID of the running ADB server, or `null` when not determined. */
  pid?: number | null;
  /** ADB server host (from `ADB_SERVER_HOST`, default `127.0.0.1`). */
  host?: string;
  /** ADB server port (from `ADB_SERVER_PORT`, default `5037`). */
  port?: number;
}

/**
 * Checks whether the ADB server is reachable and returns version info.
 * @param adbClient - The AdbClient to probe.
 * @returns Runtime info about the ADB installation.
 */
async function getAdbRuntimeInfo(adbClient: AdbClient): Promise<AdbRuntimeInfo> {
  const host = adbClient.getServerHost();
  const port = adbClient.getServerPort();
  const exePath = await adbClient.getAdbExecutablePath();

  const installed = await adbClient.verifyAdb();
  if (!installed) {
    return {
      installed: false,
      message:
        'ADB server not reachable (check ADB_SERVER_HOST / ADB_SERVER_PORT or start adb server)',
      path: exePath,
      host,
      port,
    };
  }

  const versionResult = await adbClient.getAdbVersion();
  const pid = await adbClient.getServerPid();

  if (!versionResult.success) {
    return {
      installed: true,
      message: versionResult.error || 'ADB detected',
      path: exePath,
      pid,
      host,
      port,
    };
  }

  return {
    installed: true,
    version: versionResult.output || 'ADB detected',
    path: exePath,
    pid,
    host,
    port,
  };
}

/** Parsed CLI arguments for WiFi pairing/connect at startup. */
interface CliWifiArgs {
  pairingAddress?: string;
  pairingIp?: string;
  pairingPort?: string;
  pairingCode?: string;
  connectAddress?: string;
  connectIp?: string;
  connectPort?: string;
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
    connectAddress: getCliArgValue(
      '--connect-address',
      '--adb-connect-address',
      '--device-address',
    ),
    connectIp: getCliArgValue('--connect-ip', '--device-ip', '--adb-connect-ip'),
    connectPort: getCliArgValue('--connect-port', '--device-port', '--adb-connect-port'),
  };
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

function describeLocalIpv4Ranges(limit = 4): string {
  try {
    const nets = os.networkInterfaces();
    const ranges = new Set<string>();

    for (const iface of Object.values(nets)) {
      for (const entry of iface || []) {
        if (entry?.family !== 'IPv4' || entry.internal) continue;
        const parts = entry.address.split('.');
        if (parts.length !== 4) continue;
        ranges.add(`${parts[0]}.${parts[1]}.${parts[2]}.x`);
      }
    }

    const preview = Array.from(ranges).slice(0, limit);
    return preview.length > 0 ? preview.join(', ') : 'nieznane';
  } catch {
    return 'nieznane';
  }
}

function parseKnownConnectPorts(): number[] {
  const raw =
    process.env.ADB_WIFI_KNOWN_CONNECT_PORTS ?? '5555,37099,37173,37265,37331,37489,37557';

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
  pollIntervalMs = 1000,
): Promise<string | null> {
  const startedAt = Date.now();

  while (Date.now() - startedAt < timeoutMs) {
    // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
    const endpoint = await adbClient.discoverWifiConnectEndpoint(host);
    if (endpoint) {
      return endpoint;
    }

    await new Promise((resolve) => setTimeout(resolve, pollIntervalMs));
  }

  return null;
}

async function captureConnectMdnsSnapshot(
  adbClient: AdbClient,
  host: string,
  previewLimit = 8,
): Promise<string> {
  try {
    const services = await adbClient.listMdnsServices();
    const connectServices = services.filter((service) => service.type === '_adb-tls-connect._tcp');
    const matchingHostServices = connectServices.filter((service) =>
      service.endpoint.startsWith(`${host}:`),
    );

    const matchingPreview =
      matchingHostServices
        .slice(0, previewLimit)
        .map((service) => `${service.name}=>${service.endpoint}`)
        .join(' | ') || 'none';

    const allPreview =
      connectServices
        .slice(0, previewLimit)
        .map((service) => `${service.name}=>${service.endpoint}`)
        .join(' | ') || 'none';

    return `mDNS connect services snapshot: host=${host}, matching=${matchingHostServices.length}/${connectServices.length}, total=${services.length}, matchingPreview=${matchingPreview}, allPreview=${allPreview}`;
  } catch (error: unknown) {
    const err = error as { message?: string };
    return `mDNS connect services snapshot unavailable for host=${host}: ${err.message || 'unknown error'}`;
  }
}

async function resolveConnectEndpointAfterPairing(
  adbClient: AdbClient,
  pairingAddress: string,
  options?: {
    discoveryTimeoutMs?: number;
    discoveryPollIntervalMs?: number;
    onMdnsFallback?: (snapshot: string) => void;
    onMdnsValidationFail?: (endpoint: string, error: string) => void;
  },
): Promise<{ endpoint: string | null; source: 'mdns' | 'known-port-scan' | null }> {
  const host = extractHost(pairingAddress);
  const discovered = await discoverConnectEndpointWithRetry(
    adbClient,
    host,
    options?.discoveryTimeoutMs ?? 15000,
    options?.discoveryPollIntervalMs ?? 1000,
  );

  if (discovered) {
    // Validate the mDNS endpoint with a real connect attempt before accepting it.
    // mDNS can return stale entries from a previous pairing session on a different port.
    const validation = await adbClient.connectWifi(discovered);
    if (validation.success) {
      return { endpoint: discovered, source: 'mdns' };
    }

    const validationError = validation.error || 'Connection refused';
    console.error(
      `[WARN][connect-resolve] mDNS endpoint ${discovered} failed validation: ${validationError}. Falling back to port scan.`,
    );
    options?.onMdnsValidationFail?.(discovered, validationError);
    // fall through to port scan
  }

  const mdnsSnapshot = await captureConnectMdnsSnapshot(adbClient, host);
  options?.onMdnsFallback?.(mdnsSnapshot);

  const scanned = await scanKnownConnectPorts(adbClient, host, pairingAddress);
  if (scanned) {
    return { endpoint: scanned, source: 'known-port-scan' };
  }

  return { endpoint: null, source: null };
}

type PairingEndpointDiscoveryResult =
  | { status: 'found'; endpoint: string }
  | { status: 'switched-to-manual' }
  | { status: 'timeout' };

function normalizeMdnsServiceNameForMatch(value: string): string {
  return String(value || '')
    .trim()
    .toLowerCase()
    .replace(ADB_TLS_PAIRING_SUFFIX_RE, '')
    .replace(LOCAL_SUFFIX_RE, '')
    .replace(TRAILING_DOT_RE, '');
}

async function discoverPairingEndpointWithRetry(
  adbClient: AdbClient,
  serviceName: string,
  options: {
    timeoutMs: number;
    pollIntervalMs: number;
    shouldAbort: () => boolean;
    onPollLog?: (line: string) => void;
  },
): Promise<PairingEndpointDiscoveryResult> {
  const startedAt = Date.now();
  const expectedServiceName = normalizeMdnsServiceNameForMatch(serviceName);
  let pollCount = 0;
  let consecutiveEmptyPolls = 0;

  while (Date.now() - startedAt < options.timeoutMs) {
    pollCount += 1;

    if (options.shouldAbort()) {
      options.onPollLog?.(
        `QR discovery aborted by user after poll #${pollCount - 1} (switch to manual requested).`,
      );
      return { status: 'switched-to-manual' };
    }

    // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
    const services = await adbClient.listMdnsServices();
    const pairingServices = services.filter((service) => service.type === '_adb-tls-pairing._tcp');
    const connectServices = services.filter((service) => service.type === '_adb-tls-connect._tcp');

    const matched = pairingServices.find(
      (service) =>
        normalizeMdnsServiceNameForMatch(service.name) === expectedServiceName &&
        !!service.endpoint,
    );

    const pairingPreview =
      pairingServices
        .slice(0, 5)
        .map((service) => `${service.name}=>${service.endpoint}`)
        .join(' | ') || 'none';

    options.onPollLog?.(
      `mDNS poll #${pollCount}: total=${services.length}, pairing=${pairingServices.length}, connect=${connectServices.length}, expected=${serviceName}, matched=${matched ? matched.endpoint : 'none'}, pairingPreview=${pairingPreview}`,
    );

    if (services.length === 0) {
      consecutiveEmptyPolls += 1;
      if (consecutiveEmptyPolls === 5) {
        options.onPollLog?.(
          'mDNS WARN: 5 consecutive empty polls. Upewnij się że serwer ADB działa i że telefon jest w tej samej sieci WiFi co komputer. Jeśli kod QR nie został jeszcze zeskanowany – zrób to teraz.',
        );
      } else if (consecutiveEmptyPolls > 0 && consecutiveEmptyPolls % 20 === 0) {
        options.onPollLog?.(
          `mDNS WARN: ${consecutiveEmptyPolls} consecutive empty polls. Sprawdź firewall/sieć lub użyj metody ręcznej.`,
        );
        const localRanges = describeLocalIpv4Ranges();
        options.onPollLog?.(
          `mDNS DIAG: Najczęstsza przyczyna to inna podsieć WiFi telefonu i komputera (lub sieć gościnna/AP isolation). Host widzi lokalne zakresy: ${localRanges}. Upewnij się, że telefon jest w tym samym segmencie LAN.`,
        );
      }
    } else {
      consecutiveEmptyPolls = 0;
    }

    if (matched?.endpoint) {
      return { status: 'found', endpoint: matched.endpoint };
    }

    await new Promise((resolve) => setTimeout(resolve, options.pollIntervalMs));
  }

  return { status: 'timeout' };
}

async function scanKnownConnectPorts(
  adbClient: AdbClient,
  host: string,
  pairingAddress?: string,
): Promise<string | null> {
  const knownPorts = parseKnownConnectPorts();
  const { maxAttempts, perAttemptTimeoutMs } = getConnectScanLimits();
  const pairingPort = pairingAddress ? extractPort(pairingAddress) : null;

  const scanPorts = pairingPort
    ? [pairingPort, ...knownPorts.filter((port) => port !== pairingPort)]
    : knownPorts;

  const limitedPorts = scanPorts.slice(0, maxAttempts);
  console.error(
    `[INFO] mDNS connect endpoint missing, scanning known ports for ${host} (limit=${limitedPorts.length}, timeout=${perAttemptTimeoutMs}ms each)...`,
  );

  for (const port of limitedPorts) {
    const candidate = `${host}:${port}`;
    console.error(`[INFO] Trying ADB connect candidate: ${candidate}`);
    // biome-ignore lint/performance/noAwaitInLoops: sequential port scan returns first success
    const result = await adbClient.connectWifi(candidate, perAttemptTimeoutMs);

    if (result.success) {
      console.error(`[INFO] Known-port scan connected successfully: ${candidate}`);
      return candidate;
    }

    console.error(`[WARN] Candidate failed: ${candidate} (${result.error || 'unknown error'})`);
  }

  return null;
}

async function validateConnectedDeviceState(
  adbClient: AdbClient,
  expectedAddress: string,
): Promise<boolean> {
  const devices = await adbClient.listDevices();
  const connectedDevices = devices.filter((device) => device.state === 'device');

  if (connectedDevices.length === 0) {
    console.error(
      '[WARN] ADB connect reported success, but adb devices -l has no device in state "device".',
    );
    return false;
  }

  const host = extractHost(expectedAddress);
  const exactMatch = connectedDevices.find((device) => device.serial === expectedAddress);
  const hostMatch = connectedDevices.find((device) => device.serial.startsWith(`${host}:`));
  const matched = exactMatch || hostMatch;

  if (matched) {
    adbClient.setDevice(matched.serial);
    console.error(
      `[INFO] Connection validated via adb devices -l: ${matched.serial} (${matched.model || 'unknown model'})`,
    );
    return true;
  }

  console.error(`[WARN] Connected devices found, but none match expected WiFi host ${host}.`);
  return false;
}

/**
 * Launches the Electron desktop app to display the admin dashboard UI.
 *
 * The MCP server writes its HTTP port to DASHBOARD_PORT_FILE, then spawns
 * the Electron process which reads that file and loads the dashboard URL.
 * Electron runs as a detached child process with no stdio connection so it
 * doesn't interfere with the MCP stdio transport used by AI agents.
 *
 * The Electron binary is spawned WITHOUT a script argument — in GUI mode,
 * Electron automatically loads the entry point from package.json's "main"
 * field (set to electron/launcher.cjs by @electron/packager's extraMetadata).
 *
 * ANDROID_MCP_SERVER_RUNNING=1 tells the launcher "the server is already
 * running, don't spawn another one" — this prevents an infinite loop.
 *
 * Falls back to opening the default browser if Electron is not available.
 */
async function launchElectronUI(url: string): Promise<boolean> {
  const electronBinary = await resolveElectronBinary();
  if (electronBinary) {
    try {
      // ELECTRON_RUN_AS_NODE makes Electron behave as plain Node.js (no GUI).
      // Remove it so the Electron binary gets its full BrowserWindow API.
      // IMPORTANT: We must REMOVE the key, not set it to `undefined`. Setting
      // to `undefined` leaves the key in the object and child_process serialises
      // it as the string "undefined" (truthy), causing the launcher guard to
      // respawn infinitely. Destructuring with rest creates a clean object.
      const { ELECTRON_RUN_AS_NODE: _removed, ...envWithoutNode } = process.env;
      void _removed;
      const env = { ...envWithoutNode, ANDROID_MCP_SERVER_RUNNING: '1' };
      const child = spawn(electronBinary, [], {
        detached: true,
        stdio: 'ignore',
        env,
        windowsHide: false,
      });
      child.unref();
      return true;
    } catch {
      // Fall through to browser fallback
    }
  }

  // Fallback: open in default browser
  return openUrlInBrowser(url);
}

/**
 * Resolves the path to the Electron binary.
 * Reads path.txt from the electron package (written during postinstall)
 * to find the binary in node_modules/electron/dist/.
 * Falls back to node_modules/.bin/electron on Unix systems.
 */
async function resolveElectronBinary(): Promise<string | null> {
  // When running inside the packaged Electron app, the current process itself
  // IS the Electron binary. Re-use it instead of looking for node_modules/electron,
  // which doesn't exist in the installed package and would cause a browser fallback.
  const resourcesPath = (process as NodeJS.Process & { resourcesPath?: string }).resourcesPath;
  if (resourcesPath) {
    try {
      await fs.access(process.execPath);
      return process.execPath;
    } catch {
      // packaged binary not accessible — fall through to node_modules resolution
    }
  }

  try {
    // The electron package writes path.txt during postinstall, containing
    // the relative binary name (e.g. "electron.exe" on Windows, "electron"
    // on Linux/macOS). The actual binary is in node_modules/electron/dist/.
    const electronDir = path.join(PROJECT_ROOT, 'node_modules', 'electron');
    const pathTxtPath = path.join(electronDir, 'path.txt');
    try {
      const pathTxt = readFileSync(pathTxtPath, 'utf8').trim();
      const binaryPath = path.join(electronDir, 'dist', pathTxt);
      await fs.access(binaryPath);
      return binaryPath;
    } catch {
      // path.txt or binary missing — try .bin fallback (Unix only)
    }

    // Fallback: .bin symlink (works on Linux/macOS, not reliable on Windows)
    if (process.platform !== 'win32') {
      const { realpath } = await fs;
      const binPath = path.join(PROJECT_ROOT, 'node_modules', '.bin', 'electron');
      try {
        await fs.access(binPath);
        return await realpath(binPath);
      } catch {
        // .bin not available either
      }
    }

    return null;
  } catch {
    return null;
  }
}

async function openUrlInBrowser(url: string): Promise<boolean> {
  try {
    if (process.platform === 'win32') {
      const child = spawn('cmd', ['/c', 'start', '', url], {
        detached: true,
        stdio: 'ignore',
        windowsHide: true,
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
  const lines = text
    .split(SPLIT_CRLF_RE)
    .map((line) => line.trimEnd())
    .filter(Boolean);
  for (const line of lines) {
    console.error(`${prefix} ${line}`);
  }
}

async function runNpmBuildUi(cwd: string): Promise<boolean> {
  const npmExecutable = process.platform === 'win32' ? 'npm.cmd' : 'npm';

  return new Promise((resolve) => {
    const child = spawn(npmExecutable, ['run', 'build:ui'], {
      cwd,
      stdio: ['ignore', 'pipe', 'pipe'],
      windowsHide: true,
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

  console.error(
    '[INFO] Startup UI build artifacts missing. Running `npm run build:ui` automatically...',
  );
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

/**
 * Runs the interactive QR-code WiFi pairing wizard. Generates a pairing
 * payload, displays a QR code in the terminal/admin UI, and polls for the
 * device to appear via mDNS discovery.
 * @param adbClient - The AdbClient to use for pairing.
 * @returns The resulting WiFi config on success, or `null` on failure/cancel.
 */
// biome-ignore lint/complexity/noExcessiveCognitiveComplexity: QR pairing setup with mDNS discovery, QR cycling, and multi-step connection flow
async function runQrPairingSetup(adbClient: AdbClient): Promise<StartupWifiConfig | null> {
  const previousTerminalMirrorSink = terminalMirrorSink;
  let keepWebUiActive = false;
  let stopActiveSessionsHeartbeat: () => void = () => {};

  try {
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
    type PairingMethodChoice = 'qr' | 'manual';

    const diagnosticsLog: string[] = [];
    let setupPhase: SetupPhase = 'init';
    let setupStatusMessage = 'Inicjalizacja setupu WiFi...';
    let setupStatusLevel: SetupStatusLevel = 'info';
    let highlightConnectManual = false;
    let showConnectStep = false;
    let selectedTransport: TransportChoice | null = null;
    let selectedPairingMethod: PairingMethodChoice | null = null;
    let suggestedConnectAddress: string | undefined;
    let activeSessions: SetupActiveSession[] = [];
    let activeSessionsHeartbeat: NodeJS.Timeout | null = null;
    let wifiReconnectInFlight = false;
    let mdnsAutoConnectInFlight = false;
    let mdnsReconnectInFlight = false;
    let lastMdnsAutoConnectAttemptMs = 0;
    let lastMdnsReconnectAttemptMs = 0;

    const getDiagnosticsSnapshot = (): {
      phase: SetupPhase;
      statusLevel: SetupStatusLevel;
      statusMessage: string;
      elapsedMs: number;
      timeoutMs: number;
      logs: string[];
      highlightConnectManual: boolean;
      showConnectStep: boolean;
      transport: TransportChoice | null;
      pairingMethod: PairingMethodChoice | null;
      suggestedConnectAddress?: string;
      activeSessions: SetupActiveSession[];
      activeTools: RealtimeToolState[];
      aiAgents: RealtimeAgentState[];
      toolProgress: ToolProgressSnapshot[];
    } => ({
      phase: setupPhase,
      statusLevel: setupStatusLevel,
      statusMessage: setupStatusMessage,
      elapsedMs: Date.now() - setupStartedAt,
      timeoutMs: 0,
      logs: [...diagnosticsLog],
      highlightConnectManual,
      showConnectStep: showConnectStep && activeSessions.length === 0,
      transport: selectedTransport,
      pairingMethod: selectedPairingMethod,
      suggestedConnectAddress,
      activeSessions: [...activeSessions],
      activeTools: getRealtimeToolsSnapshot(),
      aiAgents: getRealtimeAgentsSnapshot(),
      toolProgress: getToolProgressSnapshot(),
    });

    const emitDiagnosticSnapshot = (): void => {
      socketServer?.emit('diagnostic-snapshot', getDiagnosticsSnapshot());
    };

    const throttle = (fn: () => void, delayMs: number): (() => void) => {
      let timer: NodeJS.Timeout | null = null;
      let lastCall = 0;
      return () => {
        const now = Date.now();
        if (now - lastCall >= delayMs) {
          lastCall = now;
          fn();
        } else {
          if (timer) clearTimeout(timer);
          timer = setTimeout(
            () => {
              lastCall = Date.now();
              fn();
            },
            delayMs - (now - lastCall),
          );
        }
      };
    };

    const emitDiagnosticSnapshotThrottled = throttle(emitDiagnosticSnapshot, 150);

    const getPreferredWifiEndpoint = (session: SetupActiveSession): string | undefined => {
      const candidates = [session.endpoint, session.serial];
      return candidates.find((value): value is string => {
        if (typeof value !== 'string') return false;
        const trimmed = value.trim();
        return trimmed.length > 0 && trimmed.includes(':') && !isLikelyMdnsWifiSerial(trimmed);
      });
    };

    const getCanonicalSessionKey = (session: SetupActiveSession): string => {
      if (session.transport === 'usb') {
        return `usb:${session.serial || session.label}`;
      }

      const preferredEndpoint = getPreferredWifiEndpoint(session);
      if (preferredEndpoint) {
        return `wifi:${preferredEndpoint}`;
      }

      const mdnsIdentity = [session.serial, session.endpoint].find(
        (value): value is string =>
          typeof value === 'string' && value.trim().length > 0 && isLikelyMdnsWifiSerial(value),
      );

      if (mdnsIdentity) {
        return `wifi-mdns:${mdnsIdentity}`;
      }

      return `wifi-label:${session.label}`;
    };

    const isGenericWizardWifiLabel = (session: SetupActiveSession): boolean => {
      return (
        session.transport === 'wifi' &&
        session.source === 'wizard' &&
        Boolean(session.endpoint) &&
        session.label.trim() === `WiFi ${session.endpoint}`
      );
    };

    const buildSessionLabel = (params: {
      transport: SetupActiveSession['transport'];
      model?: string;
      serial?: string;
      endpoint?: string;
      fallbackLabel?: string;
      isEmulator?: boolean;
    }): string => {
      const model = params.model?.trim();
      const serial = params.serial?.trim();
      const endpoint = params.endpoint?.trim();
      const fallbackLabel = params.fallbackLabel?.trim();
      const isEmulator = params.isEmulator === true;

      if (params.transport === 'wifi') {
        if (model) return model;
        if (fallbackLabel) return fallbackLabel;
        if (endpoint) return `WiFi ${endpoint}`;
        if (serial) return serial;
        return 'WiFi';
      }

      // USB transport — emulators are reported as USB by adb
      if (model && serial) return `${model} (${serial})`;
      if (model) return model;
      if (serial) return serial;
      if (isEmulator) return fallbackLabel || 'Emulator';
      return fallbackLabel || 'USB';
    };

    const pickBetterLabel = (current: SetupActiveSession, incoming: SetupActiveSession): string => {
      if (!isGenericWizardWifiLabel(current) && isGenericWizardWifiLabel(incoming)) {
        return current.label;
      }

      if (!isGenericWizardWifiLabel(incoming) && isGenericWizardWifiLabel(current)) {
        return incoming.label;
      }

      return incoming.label.length > current.label.length ? incoming.label : current.label;
    };

    const scoreSession = (session: SetupActiveSession): number => {
      let score = 0;
      if (session.online) score += 100;
      if (session.state === 'connected') score += 50;
      if (getPreferredWifiEndpoint(session)) score += 20;
      if (session.serial && !isLikelyMdnsWifiSerial(session.serial)) score += 10;
      if (!isGenericWizardWifiLabel(session)) score += 5;
      return score;
    };

    const mergeDuplicateSessions = (
      current: SetupActiveSession,
      incoming: SetupActiveSession,
    ): SetupActiveSession => {
      const preferred = scoreSession(incoming) > scoreSession(current) ? incoming : current;
      const other = preferred === current ? incoming : current;

      const serialCandidates = [preferred.serial, other.serial].filter(
        (value): value is string => typeof value === 'string' && value.trim().length > 0,
      );
      const endpointCandidates = [preferred.endpoint, other.endpoint].filter(
        (value): value is string => typeof value === 'string' && value.trim().length > 0,
      );

      const serial =
        serialCandidates.find((value) => !isLikelyMdnsWifiSerial(value)) || serialCandidates[0];
      const endpoint =
        endpointCandidates.find((value) => !isLikelyMdnsWifiSerial(value)) || endpointCandidates[0];

      return {
        ...other,
        ...preferred,
        id: preferred.id,
        label: pickBetterLabel(current, incoming),
        serial,
        endpoint,
        online: Boolean(current.online || incoming.online),
        state:
          current.state === 'connected' || incoming.state === 'connected'
            ? 'connected'
            : preferred.state,
        disconnectedManually: Boolean(
          current.disconnectedManually || incoming.disconnectedManually,
        ),
      };
    };

    const dedupeActiveSessions = (sessions: SetupActiveSession[]): SetupActiveSession[] => {
      const deduped = new Map<string, SetupActiveSession>();

      for (const session of sessions) {
        const key = getCanonicalSessionKey(session);
        const existing = deduped.get(key);
        if (!existing) {
          deduped.set(key, session);
          continue;
        }

        deduped.set(key, mergeDuplicateSessions(existing, session));
      }

      return Array.from(deduped.values());
    };

    const setActiveSessions = (sessions: SetupActiveSession[]): void => {
      activeSessions = dedupeActiveSessions(sessions);
      emitDiagnosticSnapshot();
    };

    const isSessionOnline = (session: SetupActiveSession, serial: string): boolean => {
      if (session.serial && serial === session.serial) {
        return true;
      }

      if (session.transport === 'wifi') {
        const endpointHost = session.endpoint ? extractHost(session.endpoint) : null;
        if (endpointHost && serial.startsWith(`${endpointHost}:`)) {
          return true;
        }
      }

      return false;
    };

    const isLikelyMdnsWifiSerial = (serial: string): boolean => {
      const normalized = serial.toLowerCase();
      return normalized.includes('_adb-tls-connect._tcp') || normalized.startsWith('adb-');
    };

    const isLikelyWifiSerial = (serial: string): boolean => {
      return serial.includes(':') || isLikelyMdnsWifiSerial(serial);
    };

    const toOfflineRetainedSessions = (sessions: SetupActiveSession[]): SetupActiveSession[] => {
      return sessions
        .filter((session) => !session.disconnectedManually)
        .map((session) => ({
          ...session,
          state: session.transport === 'wifi' ? 'pending' : session.state,
          online: false,
        }));
    };

    const sessionsFromConnectedDevices = (
      devices: Array<{ serial: string; model?: string; product?: string; device?: string }>,
      source: SetupActiveSession['source'] = 'detected',
    ): SetupActiveSession[] => {
      const adbPath = adbClient.getAdbExecutableSync();
      return devices.map((device) => {
        const wifi = isLikelyWifiSerial(device.serial);
        const emulator = isEmulatorByMetadata(device);
        return {
          id: `${wifi ? 'wifi' : 'usb'}:${device.serial}`,
          transport: wifi ? 'wifi' : 'usb',
          state: 'connected',
          source,
          label: buildSessionLabel({
            transport: wifi ? 'wifi' : 'usb',
            model: device.model,
            serial: device.serial,
            endpoint: wifi ? device.serial : undefined,
            fallbackLabel: device.serial,
            isEmulator: emulator,
          }),
          serial: device.serial,
          endpoint: wifi ? device.serial : undefined,
          online: true,
          disconnectedManually: false,
          model: device.model,
          product: device.product,
          device: device.device,
          adbPath,
          isEmulator: emulator,
        } satisfies SetupActiveSession;
      });
    };

    const attachMdnsSerialToSingleWizardWifiSession = (
      sessions: SetupActiveSession[],
      connectedDevices: Array<{ serial: string; model?: string }>,
    ): SetupActiveSession[] => {
      const wizardWifiSessions = sessions.filter(
        (session) => session.transport === 'wifi' && session.source === 'wizard',
      );

      if (wizardWifiSessions.length !== 1) {
        return sessions;
      }

      const disconnectedMdnsDevices = connectedDevices.filter(
        (device) =>
          isLikelyMdnsWifiSerial(device.serial) &&
          !sessions.some((session) => isSessionOnline(session, device.serial)),
      );

      if (disconnectedMdnsDevices.length !== 1) {
        return sessions;
      }

      const mdnsSerial = disconnectedMdnsDevices[0].serial;

      return sessions.map((session) => {
        if (!(session.transport === 'wifi' && session.source === 'wizard')) {
          return session;
        }

        return {
          ...session,
          serial: mdnsSerial,
          online: true,
          state: 'connected',
          disconnectedManually: false,
        };
      });
    };

    const waitForSessionDisconnect = async (
      session: SetupActiveSession,
      timeoutMs = 4000,
      pollIntervalMs = 250,
    ): Promise<boolean> => {
      const startedAt = Date.now();

      while (Date.now() - startedAt < timeoutMs) {
        try {
          // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
          const devices = await adbClient.listDevices();
          const stillConnected = devices
            .filter((device) => device.state === 'device')
            .some((device) => isSessionOnline(session, device.serial));

          if (!stillConnected) {
            return true;
          }
        } catch {
          // Ignore transient list failures while waiting for disconnect to settle.
        }

        await new Promise((resolve) => setTimeout(resolve, pollIntervalMs));
      }

      return false;
    };

    const refreshActiveSessionsHealth = async (): Promise<void> => {
      try {
        const devices = await adbClient.listDevices();
        const connectedDevices = devices.filter((device) => device.state === 'device');
        const connectedSerials = new Set(connectedDevices.map((device) => device.serial));
        const wizardFlowActive =
          Boolean(selectedTransport) &&
          setupPhase !== 'finished' &&
          setupPhase !== 'error' &&
          setupPhase !== 'timeout';
        const preferredSource: SetupActiveSession['source'] = wizardFlowActive
          ? 'wizard'
          : 'detected';

        if (activeSessions.length === 0) {
          if (connectedDevices.length > 0) {
            setActiveSessions(sessionsFromConnectedDevices(connectedDevices, preferredSource));
          } else if (
            !mdnsAutoConnectInFlight &&
            Date.now() - lastMdnsAutoConnectAttemptMs >= 10000
          ) {
            lastMdnsAutoConnectAttemptMs = Date.now();
            mdnsAutoConnectInFlight = true;
            // No devices in adb list — probe mDNS for _adb-tls-connect services
            // and auto-connect. This handles the case where the phone shows
            // "Currently connected" but the ADB server hasn't established the
            // connection yet (requires explicit adb connect <ip:port>).
            // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: mDNS auto-connect probe with filtering and connection attempts
            void (async () => {
              try {
                const mdnsServices = await adbClient.listMdnsServices();
                const connectServices = mdnsServices.filter(
                  (s) => s.type === '_adb-tls-connect._tcp' && Boolean(s.endpoint),
                );
                if (connectServices.length === 0) return;
                pushDiagnostic(
                  'info',
                  `Auto-detect: Znaleziono ${connectServices.length} usługę/_adb-tls-connect mDNS: ${connectServices.map((s) => s.endpoint).join(', ')}. Próba połączenia...`,
                );
                for (const service of connectServices) {
                  // biome-ignore lint/performance/noAwaitInLoops: sequential connect attempts with result checks
                  const result = await adbClient.connectWifi(service.endpoint, 5000);
                  if (!result.success) {
                    pushDiagnostic(
                      'info',
                      `Auto-detect: Połączenie z ${service.endpoint} nieudane: ${result.error || 'unknown'}`,
                    );
                    continue;
                  }
                  const devicesAfter = await adbClient.listDevices();
                  const connectedAfter = devicesAfter.filter((d) => d.state === 'device');
                  if (connectedAfter.length > 0) {
                    pushDiagnostic(
                      'info',
                      `Auto-detect: Połączono z ${service.endpoint}. Rejestruję sesje.`,
                    );
                    setAndTrackActiveSessions(
                      sessionsFromConnectedDevices(connectedAfter, 'detected'),
                    );
                    return;
                  }
                }
              } catch {
                // Best-effort scan — ignore errors
              } finally {
                mdnsAutoConnectInFlight = false;
              }
            })();
          }
          return;
        }

        const wifiSessions = activeSessions.filter((session) => session.transport === 'wifi');

        // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: session reconciliation with per-session state transitions
        const nextSessions = activeSessions.map((session) => {
          if (session.disconnectedManually) {
            return {
              ...session,
              online: false,
              state: session.transport === 'wifi' ? 'pending' : session.state,
            };
          }

          let matchedSerial = Array.from(connectedSerials).find((serial) =>
            isSessionOnline(session, serial),
          );

          // Fallback for ADB WiFi sessions that may switch to mDNS-style serials
          // after daemon restart (e.g. adb-xxxx._adb-tls-connect._tcp), where host:port
          // matching no longer works.
          if (
            !matchedSerial &&
            session.transport === 'wifi' &&
            connectedDevices.length === 1 &&
            wifiSessions.length === 1
          ) {
            const candidate = connectedDevices[0].serial;
            if (isLikelyMdnsWifiSerial(candidate)) {
              matchedSerial = candidate;
            }
          }

          const matchedDevice = matchedSerial
            ? connectedDevices.find((device) => device.serial === matchedSerial)
            : undefined;

          const online = Boolean(matchedSerial);
          const emulatorFlag = matchedDevice
            ? isEmulatorByMetadata(matchedDevice)
            : session.isEmulator;
          return {
            ...session,
            label: buildSessionLabel({
              transport: session.transport,
              model: matchedDevice?.model,
              serial: matchedSerial ?? session.serial,
              endpoint: session.endpoint,
              fallbackLabel: session.label,
              isEmulator: emulatorFlag,
            }),
            serial: matchedSerial ?? session.serial,
            online,
            isEmulator: emulatorFlag,
            state:
              session.transport === 'wifi' ? (online ? 'connected' : 'pending') : session.state,
          };
        });

        const normalizedSessions = attachMdnsSerialToSingleWizardWifiSession(
          nextSessions,
          connectedDevices,
        );

        const missingConnectedDevices = connectedDevices.filter(
          (device) =>
            !normalizedSessions.some((session) => isSessionOnline(session, device.serial)),
        );

        const mergedSessions =
          missingConnectedDevices.length > 0
            ? [
                ...normalizedSessions,
                ...sessionsFromConnectedDevices(missingConnectedDevices, preferredSource),
              ]
            : normalizedSessions;

        activeSessions = dedupeActiveSessions(mergedSessions);
        emitDiagnosticSnapshot();

        // --- mDNS auto-reconnect for offline WiFi sessions ---
        // When the user toggles Wireless Debugging on the phone the ADB
        // connection drops and sessions go offline. This block probes mDNS for
        // _adb-tls-connect._tcp services and tries to reconnect, so the session
        // turns green again automatically without any manual action.
        const offlineWifiSessions = activeSessions.filter(
          (s) => s.transport === 'wifi' && !s.online && !s.disconnectedManually,
        );
        if (
          offlineWifiSessions.length > 0 &&
          connectedDevices.length === 0 &&
          !mdnsReconnectInFlight &&
          Date.now() - lastMdnsReconnectAttemptMs >= 10000
        ) {
          lastMdnsReconnectAttemptMs = Date.now();
          mdnsReconnectInFlight = true;
          // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: mDNS reconnect with host extraction and connection retry logic
          void (async () => {
            try {
              // Extract IP hosts from offline sessions (endpoint or serial may
              // contain "host:port" or an mDNS serial like "adb-xxx._adb-tls-…").
              const offlineHosts = [
                ...new Set(
                  offlineWifiSessions
                    .map((s) => {
                      const ep = [s.endpoint, s.serial].find((v) => v && IP_PORT_PREFIX_RE.test(v));
                      return ep ? ep.split(':')[0] : null;
                    })
                    .filter((h): h is string => Boolean(h)),
                ),
              ];
              const mdnsServices = await adbClient.listMdnsServices();
              const connectServices = mdnsServices.filter(
                (s) => s.type === '_adb-tls-connect._tcp' && Boolean(s.endpoint),
              );
              // Prefer services from the same host IP as the offline sessions,
              // but fall back to any discovered service when we cannot extract
              // a host (e.g. mDNS-format serials).
              const candidates =
                offlineHosts.length > 0
                  ? connectServices.filter((s) =>
                      offlineHosts.some((h) => s.endpoint.startsWith(`${h}:`)),
                    )
                  : connectServices;
              if (candidates.length === 0) return;
              pushDiagnostic(
                'info',
                `Auto-reconnect: wykryto offline sesję WiFi, próba ponownego połączenia z: ${candidates.map((s) => s.endpoint).join(', ')}`,
              );
              for (const service of candidates) {
                // biome-ignore lint/performance/noAwaitInLoops: sequential reconnect attempts with result checks
                const result = await adbClient.connectWifi(service.endpoint, 5000);
                if (!result.success) {
                  pushDiagnostic(
                    'info',
                    `Auto-reconnect: ${service.endpoint} nieudane: ${result.error ?? 'unknown'}`,
                  );
                  continue;
                }
                const devicesAfter = await adbClient.listDevices();
                const connectedAfter = devicesAfter.filter((d) => d.state === 'device');
                if (connectedAfter.length > 0) {
                  pushDiagnostic('info', `Auto-reconnect: połączono z ${service.endpoint}.`);
                  // Replace the offline WiFi sessions with fresh connected state.
                  const freshSessions = sessionsFromConnectedDevices(connectedAfter, 'detected');
                  activeSessions = dedupeActiveSessions([
                    ...activeSessions.filter(
                      (s) => !(s.transport === 'wifi' && !s.online && !s.disconnectedManually),
                    ),
                    ...freshSessions,
                  ]);
                  emitDiagnosticSnapshot();
                  return;
                }
              }
            } catch {
              // Best-effort reconnect — ignore errors
            } finally {
              mdnsReconnectInFlight = false;
            }
          })();
        }
      } catch {
        const nextSessions = activeSessions.map((session) => ({ ...session, online: false }));
        activeSessions = dedupeActiveSessions(nextSessions);
        emitDiagnosticSnapshot();
      }
    };

    stopActiveSessionsHeartbeat = (): void => {
      if (!activeSessionsHeartbeat) return;
      clearInterval(activeSessionsHeartbeat);
      activeSessionsHeartbeat = null;
    };

    const startActiveSessionsHeartbeat = (): void => {
      if (activeSessionsHeartbeat) return;
      activeSessionsHeartbeat = setInterval(() => {
        void refreshActiveSessionsHealth();
      }, 2000);
    };

    const setAndTrackActiveSessions = (sessions: SetupActiveSession[]): void => {
      setActiveSessions(sessions);
      if (sessions.length === 0) {
        stopActiveSessionsHeartbeat();
        return;
      }

      startActiveSessionsHeartbeat();
      void refreshActiveSessionsHealth();
    };

    const upsertWizardWifiSession = (
      connectAddress: string,
      state: SetupActiveSession['state'],
      online: boolean,
    ): void => {
      const nextSessions: SetupActiveSession[] = [
        ...activeSessions.filter(
          (session) => !(session.transport === 'wifi' && session.source === 'wizard'),
        ),
        {
          id: `wifi:${connectAddress}`,
          transport: 'wifi' as const,
          state,
          source: 'wizard' as const,
          label: `WiFi ${connectAddress}`,
          endpoint: connectAddress,
          online,
          disconnectedManually: false,
        },
      ];

      setAndTrackActiveSessions(nextSessions);
    };

    const attemptWizardWifiReconnect = async (
      connectAddress: string,
    ): Promise<{ success: boolean; error?: string }> => {
      if (wifiReconnectInFlight) {
        pushDiagnostic(
          'warn',
          'Ponowne łączenie WiFi jest już w toku. Poczekaj na wynik poprzedniej próby.',
        );
        return { success: false, error: 'Reconnect already in progress.' };
      }

      wifiReconnectInFlight = true;
      try {
        upsertWizardWifiSession(connectAddress, 'pending', false);
        pushDiagnostic('info', `Attempting to connect to device via WiFi: ${connectAddress}`);

        const connectResult = await adbClient.connectWifi(connectAddress, 5000);
        if (!connectResult.success) {
          pushDiagnostic(
            'warn',
            `WiFi connection failed: ${connectResult.error || 'unknown error'}`,
          );
          await refreshActiveSessionsHealth();
          return { success: false, error: connectResult.error || 'WiFi connection failed.' };
        }

        pushDiagnostic(
          'info',
          `WiFi connection established: ${connectResult.output || `connected to ${connectAddress}`}`,
        );
        const validated = await validateConnectedDeviceState(adbClient, connectAddress);

        if (!validated) {
          pushDiagnostic(
            'warn',
            'Połączenie WiFi zgłosiło sukces, ale walidacja urządzenia nie powiodła się.',
          );
          await refreshActiveSessionsHealth();
          return { success: false, error: 'Connection validation failed.' };
        }

        startupSessionReporter?.([
          {
            id: `wifi:${connectAddress}`,
            transport: 'wifi',
            state: 'connected',
            source: 'wizard',
            label: `WiFi ${connectAddress}`,
            endpoint: connectAddress,
            serial: adbClient.getDeviceSerial(),
            online: true,
            disconnectedManually: false,
          },
        ]);

        return { success: true };
      } finally {
        wifiReconnectInFlight = false;
      }
    };

    startupSessionReporter = setAndTrackActiveSessions;

    let socketServer: SocketIOServer | null = null;
    diagnosticsSnapshotBroadcaster = emitDiagnosticSnapshotThrottled;
    diagnosticsSnapshotBroadcasterImmediate = emitDiagnosticSnapshot;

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
        ts: Date.now(),
      });
      emitDiagnosticSnapshotThrottled();
    };

    const pushDiagnostic = (level: SetupStatusLevel, message: string): void => {
      const line = `[${new Date().toISOString()}] [${level.toUpperCase()}] ${message}`;
      diagnosticsLog.push(line);
      if (diagnosticsLog.length > 1000) {
        diagnosticsLog.splice(0, diagnosticsLog.length - 1000);
      }
      socketServer?.emit('diagnostic-log', {
        level,
        message,
        line,
        ts: Date.now(),
      });
      emitDiagnosticSnapshot();
    };

    const updateSetupStatus = (
      phase: SetupPhase,
      level: SetupStatusLevel,
      message: string,
    ): void => {
      setupPhase = phase;
      setupStatusLevel = level;
      setupStatusMessage = message;
      pushDiagnostic(level, `${phase}: ${message}`);
    };

    const resetWizardUiState = (message = 'Czekam na wybór transportu (USB/WiFi).'): void => {
      highlightConnectManual = false;
      showConnectStep = false;
      selectedTransport = null;
      selectedPairingMethod = null;
      suggestedConnectAddress = undefined;
      usbConnectRequests = 0;
      transportSelectionLocked = false;
      pairingMethodLocked = false;
      manualPairSubmittedCount = 0;
      connectSubmittedCount = 0;
      updateSetupStatus('waiting-choice', 'info', message);
    };

    const canSwitchPairingMethodAfterLock = (requestedMethod: PairingMethodChoice): boolean => {
      return (
        selectedPairingMethod === 'qr' &&
        requestedMethod === 'manual' &&
        setupPhase === 'discovering-pairing-endpoint'
      );
    };

    updateSetupStatus('init', 'info', 'Rozpoczęto setup.');

    const startupUiReady = await ensureStartupUiBuildArtifacts();
    if (!startupUiReady) {
      pushDiagnostic(
        'warn',
        'Startup UI build is unavailable. Electron app may show fallback message with manual build hint.',
      );
    }

    let qrPayload = adbClient.createWifiQrPairingPayload();
    const adbRuntimeInfo = await getAdbRuntimeInfo(adbClient);
    let qrImageDataUrl = await QRCode.toDataURL(qrPayload.qrPayload, {
      margin: 2,
      width: 360,
      errorCorrectionLevel: 'M',
    });

    let transportResolve: ((value: TransportChoice) => void) | null = null;
    let methodResolve: ((value: PairingMethodChoice) => void) | null = null;
    let manualPairResolve: ((value: StartupWifiConfig) => void) | null = null;
    let connectResolve: ((value: StartupWifiConfig) => void) | null = null;
    let usbConnectResolve: ((value: number) => void) | null = null;
    let usbConnectRequests = 0;
    let transportSelectionLocked = false;
    let pairingMethodLocked = false;
    let manualPairSubmittedCount = 0;
    let connectSubmittedCount = 0;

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

    pushDiagnostic(
      'info',
      'Wizard diagnostics armed: waiting for transport, pairing method, manual pair payload, and connect payload.',
    );

    const waitForUsbConnectRequest = (lastSeenRequest: number): Promise<number> =>
      new Promise((resolve) => {
        if (usbConnectRequests > lastSeenRequest) {
          resolve(usbConnectRequests);
          return;
        }

        usbConnectResolve = (nextRequestId: number) => {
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
      '.map': 'application/json; charset=utf-8',
    };

    const serveUiFile = async (
      res: http.ServerResponse,
      relativePath: string,
    ): Promise<boolean> => {
      const safeRelativePath = relativePath.replace(LEADING_SLASHES_RE, '');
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

    // ---- Secondary pairing cycle (restart after first session) ----------------
    // When the first session completes and the user resets the wizard, a new
    // pairing cycle is launched. It creates fresh promises and re-arms the
    // HTTP handler resolve callbacks, allowing a full re-pair flow.
    let repairingGeneration = 0;
    let currentCycleRejectTransport: ((e: Error) => void) | null = null;
    let currentCycleRejectMethod: ((e: Error) => void) | null = null;
    let currentCycleRejectManualPair: ((e: Error) => void) | null = null;
    let currentCycleRejectConnect: ((e: Error) => void) | null = null;

    const cancelCurrentRepairingCycle = (): void => {
      const err = new Error('Cycle cancelled');
      currentCycleRejectTransport?.(err);
      currentCycleRejectMethod?.(err);
      currentCycleRejectManualPair?.(err);
      currentCycleRejectConnect?.(err);
      currentCycleRejectTransport = null;
      currentCycleRejectMethod = null;
      currentCycleRejectManualPair = null;
      currentCycleRejectConnect = null;
    };

    const launchRepairingCycle = (): void => {
      if (!keepWebUiActive) return;

      cancelCurrentRepairingCycle();

      repairingGeneration += 1;
      const myGeneration = repairingGeneration;

      const tPromise = new Promise<TransportChoice>((resolve, reject) => {
        transportResolve = resolve;
        currentCycleRejectTransport = reject;
      });
      const mPromise = new Promise<PairingMethodChoice>((resolve, reject) => {
        methodResolve = resolve;
        currentCycleRejectMethod = reject;
      });
      const mpPromise = new Promise<StartupWifiConfig>((resolve, reject) => {
        manualPairResolve = resolve;
        currentCycleRejectManualPair = reject;
      });
      const cPromise = new Promise<StartupWifiConfig>((resolve, reject) => {
        connectResolve = resolve;
        currentCycleRejectConnect = reject;
      });

      // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: QR pairing cycle with cancellation, payload generation, and multi-step connect
      void (async () => {
        const isCancelled = () => repairingGeneration !== myGeneration;

        try {
          const cycleQrPayload = adbClient.createWifiQrPairingPayload();
          const cycleQrImageDataUrl = await QRCode.toDataURL(cycleQrPayload.qrPayload, {
            margin: 2,
            width: 360,
            errorCorrectionLevel: 'M',
          });

          if (isCancelled()) return;

          qrPayload = cycleQrPayload;
          qrImageDataUrl = cycleQrImageDataUrl;
          emitDiagnosticSnapshot();

          updateSetupStatus('waiting-choice', 'info', 'Czekam na wybór transportu (USB/WiFi).');
          pushDiagnostic('info', '[repairing] Ready for new transport selection.');

          const transport = await tPromise;
          if (isCancelled()) return;

          if (transport !== 'wifi') {
            pushDiagnostic(
              'warn',
              '[repairing] Only WiFi re-pairing is supported after initial setup.',
            );
            updateSetupStatus(
              'waiting-choice',
              'warn',
              'Tylko WiFi jest obsługiwane przy ponownym parowaniu. Wybierz WiFi.',
            );
            return;
          }

          updateSetupStatus(
            'waiting-pairing-method',
            'info',
            'Wybrano WiFi. Czekam na metodę parowania (QR / ręczna).',
          );

          const method = await mPromise;
          if (isCancelled()) return;

          let pairingAddress: string | undefined;
          let pairingCode: string | undefined;
          let effectiveMethod: PairingMethodChoice = method;

          if (effectiveMethod === 'qr') {
            updateSetupStatus(
              'discovering-pairing-endpoint',
              'info',
              `Skanuję mDNS dla usługi QR: ${cycleQrPayload.serviceName}`,
            );
            pushDiagnostic(
              'info',
              `[repairing] QR: service=${cycleQrPayload.serviceName}, timeout=120s`,
            );

            const pairingResult = await discoverPairingEndpointWithRetry(
              adbClient,
              cycleQrPayload.serviceName,
              {
                timeoutMs: 120000,
                pollIntervalMs: 1000,
                shouldAbort: () => isCancelled() || selectedPairingMethod === 'manual',
                onPollLog: (line) => pushDiagnostic('info', line),
              },
            );

            if (isCancelled()) return;

            if (pairingResult.status === 'switched-to-manual') {
              effectiveMethod = 'manual';
              updateSetupStatus(
                'pairing',
                'info',
                'Przełączono z QR na ręczne parowanie. Czekam na IP/PORT/KOD.',
              );
            } else if (pairingResult.status === 'timeout') {
              const connected = await adbClient.getConnectedDevice();
              const connectedWifiSerial = connected?.serial?.includes(':')
                ? connected.serial
                : undefined;

              if (connectedWifiSerial) {
                pairingAddress = connectedWifiSerial;
                suggestedConnectAddress = connectedWifiSerial;
                showConnectStep = false;
                highlightConnectManual = false;
                pushDiagnostic(
                  'warn',
                  `[repairing] QR mDNS timeout, but active WiFi session detected: ${connectedWifiSerial}. Skipping pair step.`,
                );
                updateSetupStatus(
                  'pairing',
                  'warn',
                  `Nie wykryto endpointu QR, ale urządzenie jest już połączone przez WiFi (${connectedWifiSerial}). Pomijam adb pair.`,
                );
              } else {
                updateSetupStatus(
                  'error',
                  'warn',
                  'Nie wykryto endpointu QR. Zresetuj kreator i spróbuj ponownie.',
                );
                return;
              }
            } else {
              pairingAddress = pairingResult.endpoint;
              pairingCode = cycleQrPayload.password;
              updateSetupStatus(
                'pairing',
                'info',
                `Wykryto endpoint: ${pairingAddress}. Parowanie QR...`,
              );

              const pairResult = await adbClient.pairWifi(pairingAddress, pairingCode);
              if (!pairResult.success) {
                updateSetupStatus(
                  'error',
                  'warn',
                  `QR pairing failed: ${pairResult.error || 'unknown error'}`,
                );
                return;
              }
              pushDiagnostic(
                'info',
                `[repairing] QR pairing successful: ${pairResult.output || 'OK'}`,
              );
            }
          }

          if (effectiveMethod === 'manual') {
            updateSetupStatus('pairing', 'info', 'Ręczne parowanie: czekam na IP/PORT/KOD...');

            const mpConfig = await mpPromise;
            if (isCancelled()) return;

            pairingAddress = mpConfig.pairingAddress;
            pairingCode = mpConfig.pairingCode;
            if (!pairingAddress || !pairingCode) {
              updateSetupStatus('error', 'warn', 'Niekompletne dane ręcznego parowania.');
              return;
            }

            const pairResult = await adbClient.pairWifi(pairingAddress, pairingCode);
            if (!pairResult.success) {
              updateSetupStatus(
                'error',
                'warn',
                `Manual pairing failed: ${pairResult.error || 'unknown error'}`,
              );
              return;
            }
            pushDiagnostic(
              'info',
              `[repairing] Manual pairing successful: ${pairResult.output || 'OK'}`,
            );
          }

          if (!pairingAddress) {
            updateSetupStatus('error', 'warn', '[repairing] Pairing address unknown.');
            return;
          }

          if (!suggestedConnectAddress) {
            updateSetupStatus(
              'discovering-connect-endpoint',
              'info',
              `Szukam endpointu _adb-tls-connect dla ${extractHost(pairingAddress)}...`,
            );

            const connectResolution = await resolveConnectEndpointAfterPairing(
              adbClient,
              pairingAddress,
              {
                discoveryTimeoutMs: 15000,
                discoveryPollIntervalMs: 1000,
                onMdnsFallback: (s) => {
                  pushDiagnostic(
                    'warn',
                    '[repairing] mDNS connect endpoint missing. Fallback: port scan.',
                  );
                  pushDiagnostic('warn', s);
                },
                onMdnsValidationFail: (endpoint, error) => {
                  pushDiagnostic(
                    'warn',
                    `[repairing] mDNS endpoint ${endpoint} rejected (${error}). Fallback: port scan.`,
                  );
                },
              },
            );

            if (isCancelled()) return;

            suggestedConnectAddress = connectResolution.endpoint || undefined;
            showConnectStep = !suggestedConnectAddress;
            highlightConnectManual = showConnectStep;

            if (suggestedConnectAddress) {
              pushDiagnostic(
                'info',
                `[repairing] Connect endpoint: ${suggestedConnectAddress} (source=${connectResolution.source})`,
              );
            } else {
              pushDiagnostic(
                'warn',
                '[repairing] Could not auto-discover connect endpoint. Manual step required.',
              );
            }
          } else {
            showConnectStep = false;
            highlightConnectManual = false;
            pushDiagnostic(
              'info',
              `[repairing] Reusing already-connected WiFi endpoint: ${suggestedConnectAddress}`,
            );
          }

          updateSetupStatus(
            showConnectStep ? 'waiting-manual-fallback' : 'waiting-connect-endpoint',
            showConnectStep ? 'warn' : 'info',
            showConnectStep
              ? 'Podaj końcowe IP/PORT połączenia ręcznie.'
              : 'Wykryto endpoint connect. Finalizuję połączenie...',
          );

          const cConfig = await cPromise;
          if (isCancelled()) return;

          const connectAddress = cConfig?.connectAddress;
          if (!connectAddress) {
            updateSetupStatus('error', 'warn', 'Nie podano końcowego Connect IP/PORT.');
            return;
          }

          updateSetupStatus(
            'completed',
            'info',
            'Wizard re-pairing complete. Łączę z urządzeniem...',
          );
          void attemptWizardWifiReconnect(connectAddress);
        } catch (error: unknown) {
          const err = error as { message?: string };
          if (err.message === 'Cycle cancelled') {
            pushDiagnostic('info', '[repairing] Cycle superseded by newer reset.');
          } else {
            pushDiagnostic('warn', `[repairing] Cycle failed: ${err.message || 'unknown error'}`);
            updateSetupStatus(
              'error',
              'warn',
              `Re-pairing failed: ${err.message || 'unknown error'}`,
            );
          }
        } finally {
          if (repairingGeneration === myGeneration) {
            currentCycleRejectTransport = null;
            currentCycleRejectMethod = null;
            currentCycleRejectManualPair = null;
            currentCycleRejectConnect = null;
          }
        }
      })();
    };
    // ---------------------------------------------------------------------------

    // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: HTTP request handler dispatching many admin UI API routes
    const setupServer = http.createServer(async (req, res) => {
      const requestUrl = req.url || '/';
      const parsedUrl = new URL(requestUrl, 'http://127.0.0.1');
      const pathname = parsedUrl.pathname;

      if (req.method === 'GET' && (pathname === '/bootstrap' || pathname === '/bootstrap/')) {
        res.writeHead(200, {
          'Content-Type': 'application/json; charset=utf-8',
          'Cache-Control': 'no-store',
        });
        res.end(
          JSON.stringify({
            qrImageDataUrl,
            serviceName: qrPayload.serviceName,
            adb: adbRuntimeInfo,
            diagnostics: getDiagnosticsSnapshot(),
          }),
        );
        return;
      }

      // IDE / AI-agent setup API used by the "Setup Android MCP Server" section
      // in the admin dashboard. Mirrors the IPC handlers in electron/launcher.cjs.
      if (req.method === 'GET' && (pathname === '/setup/detect' || pathname === '/setup/detect/')) {
        try {
          const clients = await detectSetupClients();
          res.writeHead(200, {
            'Content-Type': 'application/json; charset=utf-8',
            'Cache-Control': 'no-store',
          });
          res.end(JSON.stringify(clients));
        } catch (error: unknown) {
          const err = error as { message?: string };
          res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: err.message || 'Detection failed.' }));
        }
        return;
      }

      if (req.method === 'POST' && (pathname === '/setup/apply' || pathname === '/setup/apply/')) {
        try {
          const parsed = await parseJsonBody(req);
          const rawIds = Array.isArray(parsed.ids)
            ? parsed.ids.filter((id): id is string => typeof id === 'string')
            : [];
          const ids = rawIds as import('./setup/mcpClients.js').McpClientId[];
          const serverSpec = buildInstalledAppServerSpec();
          const results = await applySetupClients(ids, serverSpec);
          res.writeHead(200, {
            'Content-Type': 'application/json; charset=utf-8',
            'Cache-Control': 'no-store',
          });
          res.end(JSON.stringify(results));
        } catch (error: unknown) {
          const err = error as { message?: string };
          res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: err.message || 'Apply failed.' }));
        }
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
        req.method === 'GET' &&
        !pathname.startsWith('/socket.io') &&
        pathname !== '/status' &&
        !pathname.startsWith('/wizard/')
      ) {
        const served = await serveUiFile(res, pathname);
        if (served) {
          return;
        }
      }

      if (req.method === 'GET' && (pathname === '/' || pathname === '')) {
        const initialDiagnosticsPayload = JSON.stringify(getDiagnosticsSnapshot()).replace(
          /</g,
          '\\u003c',
        );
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
                  <button id="chooseUsb" class="btn-secondary" type="button">USB Cable</button>
                  <button id="chooseWifi" type="button">WiFi</button>
                </div>
            </div>

              <div id="stepUsb" class="wizard-step" style="display:none;">
                <div class="wizard-title">Step 2 (USB): Instrukcja połączenia</div>
                <p class="hint">1) Podłącz telefon kablem USB.<br/>2) Włącz USB debugging.<br/>3) Zaakceptuj fingerprint RSA na telefonie.<br/>4) Kliknij przycisk kontynuacji.</p>
                <div class="wizard-actions">
                  <button id="confirmUsb" type="button">Kontynuuj z USB</button>
                </div>
              </div>

              <div id="step2Wifi" class="wizard-step" style="display:none;">
                <div class="wizard-title">Step 2 (WiFi): Wybierz metodę parowania</div>
                <div class="wizard-actions">
                  <button id="chooseQr" type="button">Kod QR</button>
                  <button id="chooseManual" class="btn-secondary" type="button">Ręczna</button>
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
                  <button id="submitManualPair" type="button">Paruj ręcznie</button>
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
                    <button id="manualSubmit" type="button">Użyj wartości connect</button>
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
          hintManualFallback: 'Si le téléphone reste sur « Appairage de l'appareil... », utilisez les champs manuels ci-dessous.',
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
          manualSaveError: 'Échec de l'enregistrement des valeurs manuelles.',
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
          const transport = String(parsed.transport || '')
            .trim()
            .toLowerCase();
          if (transport !== 'usb' && transport !== 'wifi') {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Niepoprawny transport.' }));
            return;
          }

          selectedTransport = transport as TransportChoice;
          if (!transportSelectionLocked) {
            transportSelectionLocked = true;
            transportResolve?.(selectedTransport);
            pushDiagnostic('info', `Transport promise resolved with: ${selectedTransport}`);
          } else {
            pushDiagnostic(
              'warn',
              `Transport selection received again (${selectedTransport}) after promise was already resolved. Ignoring duplicate.`,
            );
          }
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
          const method = String(parsed.method || '')
            .trim()
            .toLowerCase();
          if (method !== 'qr' && method !== 'manual') {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Niepoprawna metoda parowania.' }));
            return;
          }

          const requestedMethod = method as PairingMethodChoice;

          if (!pairingMethodLocked) {
            selectedPairingMethod = requestedMethod;
            pairingMethodLocked = true;
            methodResolve?.(selectedPairingMethod);
            pushDiagnostic(
              'info',
              `Pairing method promise resolved with: ${selectedPairingMethod}`,
            );
            pushDiagnostic('info', `Wizard pairing method selected: ${selectedPairingMethod}`);
            res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: true,
                pairingMethod: selectedPairingMethod,
                accepted: true,
              }),
            );
            return;
          }

          if (requestedMethod === selectedPairingMethod) {
            pushDiagnostic(
              'info',
              `Wizard pairing method selected again: ${selectedPairingMethod}`,
            );
            res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: true,
                pairingMethod: selectedPairingMethod,
                accepted: true,
              }),
            );
            return;
          }

          if (canSwitchPairingMethodAfterLock(requestedMethod)) {
            selectedPairingMethod = requestedMethod;
            pushDiagnostic(
              'info',
              `Wizard pairing method switched during QR discovery: ${selectedPairingMethod}`,
            );
            res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: true,
                pairingMethod: selectedPairingMethod,
                accepted: true,
                switchedDuringDiscovery: true,
              }),
            );
            return;
          }

          pushDiagnostic(
            'warn',
            `Ignored pairing method change to '${requestedMethod}' during phase '${setupPhase}'. Effective method remains '${selectedPairingMethod}'.`,
          );
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: true,
              pairingMethod: selectedPairingMethod,
              accepted: false,
              message: `Bieżąca metoda parowania pozostaje: ${selectedPairingMethod}.`,
            }),
          );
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
          manualPairSubmittedCount += 1;

          pushDiagnostic(
            'info',
            `Manual pairing payload #${manualPairSubmittedCount}: ip=${pairingIp || '<empty>'}, port=${pairingPort || '<empty>'}, codeLength=${pairingCode.length}, selectedMethod=${selectedPairingMethod || 'n/a'}`,
          );

          if (!pairingAddress || !pairingCode) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Podaj IP, PORT i KOD parowania.' }));
            return;
          }

          manualPairResolve?.({
            pairingAddress,
            pairingCode,
          });

          if (selectedPairingMethod && selectedPairingMethod !== 'manual') {
            pushDiagnostic(
              'warn',
              `Manual pairing payload accepted while selectedPairingMethod='${selectedPairingMethod}'. Payload is stored, but this run may still be executing '${selectedPairingMethod}'.`,
            );
          }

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
          connectSubmittedCount += 1;

          pushDiagnostic(
            'info',
            `Connect payload #${connectSubmittedCount}: ip=${connectIp || '<empty>'}, port=${connectPort || '<empty>'}, pairingMethod=${selectedPairingMethod || 'n/a'}`,
          );

          if (!connectIp || !connectPort) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({ success: false, error: 'Podaj końcowe Connect IP i Connect PORT.' }),
            );
            return;
          }

          const portAsNumber = Number(connectPort);
          if (!Number.isInteger(portAsNumber) || portAsNumber < 1 || portAsNumber > 65535) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: false,
                error: 'Connect PORT musi być liczbą z zakresu 1-65535.',
              }),
            );
            return;
          }

          if (!connectAddress) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: false,
                error: 'Nie udało się zbudować adresu connect z podanych danych.',
              }),
            );
            return;
          }

          connectResolve?.({
            connectAddress,
          });

          pushDiagnostic(
            'info',
            `Connect endpoint submitted from wizard: ${connectAddress || '-'}`,
          );
          pushDiagnostic('info', `Connect promise resolved with endpoint: ${connectAddress}`);

          if (setupPhase === 'completed' || setupPhase === 'finished') {
            void attemptWizardWifiReconnect(connectAddress);
          }

          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true }));
          return;
        } catch {
          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: 'Niepoprawny JSON.' }));
          return;
        }
      }

      if (req.method === 'POST' && pathname === '/wizard/reset') {
        resetWizardUiState();
        launchRepairingCycle();
        res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
        res.end(JSON.stringify({ success: true }));
        return;
      }

      if (req.method === 'POST' && pathname === '/control/session/reconnect-endpoint') {
        try {
          const parsed = await parseJsonBody(req);
          const connectIp = String(parsed.connectIp || '').trim();
          const connectPort = String(parsed.connectPort || '').trim();
          const connectAddress = composeAddress(connectIp, connectPort);

          if (!connectIp || !connectPort) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: false,
                error: 'Connect IP and Connect PORT are required.',
              }),
            );
            return;
          }

          const portAsNumber = Number(connectPort);
          if (!Number.isInteger(portAsNumber) || portAsNumber < 1 || portAsNumber > 65535) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: false,
                error: 'Connect PORT must be a number in range 1-65535.',
              }),
            );
            return;
          }

          if (!connectAddress) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: false,
                error: 'Could not build connect address from provided values.',
              }),
            );
            return;
          }

          const reconnectResult = await attemptWizardWifiReconnect(connectAddress);
          if (!reconnectResult.success) {
            res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: false,
                error: reconnectResult.error || 'WiFi reconnect failed.',
              }),
            );
            return;
          }

          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true, connectAddress }));
          return;
        } catch {
          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: 'Invalid JSON payload.' }));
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
          res.end(
            JSON.stringify({ success: false, error: 'Nie udało się uruchomić kroku USB connect.' }),
          );
          return;
        }
      }

      if (req.method === 'POST' && pathname === '/control/stop') {
        const stopResult = await adbClient.hostAdb(['kill-server']);
        if (stopResult.success) {
          adbClient.clearDevice();
          updateSetupStatus('finished', 'warn', 'ADB server zatrzymany z panelu Web UI.');

          // Keep known sessions visible in UI after stop (marked offline), so restart
          // can attempt recovery using remembered WiFi endpoints.
          const retainedOffline = toOfflineRetainedSessions(activeSessions);
          setActiveSessions(retainedOffline);
          stopActiveSessionsHeartbeat();

          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true, message: 'ADB server stopped' }));
          return;
        }

        res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
        res.end(
          JSON.stringify({
            success: false,
            error: stopResult.error || 'Failed to stop ADB server',
          }),
        );
        return;
      }

      if (req.method === 'POST' && pathname === '/control/shutdown') {
        // Respond immediately so the UI gets confirmation before the process dies.
        res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
        res.end(JSON.stringify({ success: true, message: 'Server shutting down' }));

        // Perform graceful shutdown in the background (after the response is sent).
        // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: graceful shutdown sequence with multi-resource cleanup
        setImmediate(async () => {
          try {
            pushDiagnostic('info', 'Server shutdown requested from admin UI.');
            console.error('[INFO] Server shutdown requested from admin UI.');

            // 1. Stop session health heartbeat
            stopActiveSessionsHeartbeat();

            // Stop Playwright heartbeat
            try {
              PlaywrightController.getInstance().stopHeartbeat();
            } catch {
              // Ignore
            }

            // Clear tool progress cleanup timers
            for (const timer of toolProgressCleanupTimers.values()) {
              clearTimeout(timer);
            }
            toolProgressCleanupTimers.clear();

            // 2. Kill ADB server
            try {
              await adbClient.hostAdb(['kill-server']);
            } catch {
              // Best effort — ADB may already be down
            }
            adbClient.clearDevice();

            // 3. Close Socket.io server
            if (socketServer) {
              try {
                socketServer.close();
              } catch {
                // Ignore
              }
            }

            // 4. Close HTTP server
            try {
              setupServer.close();
            } catch {
              // Ignore
            }

            // 5. Close TCP MCP bridge (if running)
            if (tcpServerRef) {
              try {
                tcpServerRef.close();
              } catch {
                // Ignore
              }
            }

            // 6. Give sockets a moment to flush, then exit
            await new Promise((resolve) => setTimeout(resolve, 300));
            console.error('[INFO] Server shutdown complete.');
            process.exit(0);
          } catch (shutdownError) {
            const err = shutdownError as { message?: string };
            console.error(`[ERROR] Shutdown error: ${err.message || 'unknown'}`);
            process.exit(1);
          }
        });
        return;
      }

      if (req.method === 'POST' && pathname === '/control/restart') {
        const rememberedSessions = toOfflineRetainedSessions(activeSessions);
        const restartResult = await adbClient.cleanupStaleConnections();
        if (restartResult.success) {
          // Restore retained sessions first and restart health tracking.
          if (rememberedSessions.length > 0) {
            setAndTrackActiveSessions(rememberedSessions);
          }

          // Best-effort reconnect for remembered WiFi endpoints.
          const wifiEndpoints = Array.from(
            new Set(
              rememberedSessions
                .filter((session) => session.transport === 'wifi' && session.endpoint)
                .map((session) => session.endpoint as string),
            ),
          );

          for (const endpoint of wifiEndpoints) {
            // biome-ignore lint/performance/noAwaitInLoops: sequential best-effort reconnect
            const reconnectResult = await adbClient.connectWifi(endpoint, 3000);
            if (reconnectResult.success) {
              pushDiagnostic('info', `WiFi session auto-reconnected after restart: ${endpoint}`);
            }
          }

          // If there were no remembered sessions, rebuild session list from currently connected devices.
          if (rememberedSessions.length === 0) {
            try {
              const devices = await adbClient.listDevices();
              const connected = devices.filter((device) => device.state === 'device');
              if (connected.length > 0) {
                setAndTrackActiveSessions(sessionsFromConnectedDevices(connected));
              }
            } catch {
              // ignore - restart itself succeeded
            }
          }

          // Force immediate status refresh in UI.
          await refreshActiveSessionsHealth();

          updateSetupStatus('finished', 'info', 'ADB server zrestartowany z panelu Web UI.');
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: true,
              message: 'ADB server restarted',
              details: restartResult.output,
            }),
          );
          return;
        }

        res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
        res.end(
          JSON.stringify({
            success: false,
            error: restartResult.error || 'Failed to restart ADB server',
          }),
        );
        return;
      }

      if (req.method === 'POST' && pathname === '/control/download-adb') {
        try {
          const onProgress: DownloadProgressCallback = (info) => {
            if (socketServer) {
              socketServer.emit('adb-download-progress', info);
            }
          };

          const adbPath = await downloadAndInstallAdb(onProgress);

          // Set ADB_EXECUTABLE so getAdbExecutable() picks it up
          process.env.ADB_EXECUTABLE = adbPath;

          // Re-detect ADB runtime info with the new binary
          const updatedInfo = await getAdbRuntimeInfo(adbClient);

          // Emit updated adb runtime info to all connected clients
          if (socketServer) {
            socketServer.emit('adb-runtime-update', updatedInfo);
          }

          updateSetupStatus(
            'finished',
            'info',
            `ADB platform-tools downloaded and installed from Google servers.`,
          );
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: true,
              message: 'ADB downloaded and installed successfully',
              adbPath,
              adb: updatedInfo,
            }),
          );
          return;
        } catch (error) {
          const errorMsg = error instanceof Error ? error.message : String(error);
          updateSetupStatus('finished', 'error', `Failed to download ADB: ${errorMsg}`);
          res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: errorMsg }));
          return;
        }
      }

      if (req.method === 'POST' && pathname === '/control/session/disconnect') {
        try {
          const parsed = await parseJsonBody(req);
          const sessionId = String(parsed.id || '').trim();

          if (!sessionId) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Session id is required.' }));
            return;
          }

          const targetSession = activeSessions.find((session) => session.id === sessionId);
          if (!targetSession) {
            res.writeHead(404, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: `Session not found: ${sessionId}` }));
            return;
          }

          if (targetSession.transport === 'wifi') {
            const targetEndpoint = targetSession.endpoint || targetSession.serial;
            const targetSessionKey = getCanonicalSessionKey(targetSession);
            const disconnectTargets = Array.from(
              new Set(
                [targetSession.serial, targetSession.endpoint, targetEndpoint].filter(
                  (value): value is string => typeof value === 'string' && value.trim().length > 0,
                ),
              ),
            );

            if (disconnectTargets.length === 0) {
              res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
              res.end(
                JSON.stringify({
                  success: false,
                  error: 'WiFi session has no endpoint/serial to disconnect.',
                }),
              );
              return;
            }

            let disconnectResult: Awaited<ReturnType<typeof adbClient.disconnectWifi>> | null =
              null;

            for (const disconnectTarget of disconnectTargets) {
              // biome-ignore lint/performance/noAwaitInLoops: sequential attempts, breaks on first success
              const attempt = await adbClient.disconnectWifi(disconnectTarget);
              disconnectResult = attempt;
              if (attempt.success) {
                break;
              }
            }

            if (!disconnectResult?.success) {
              const disconnectError = disconnectResult?.error || 'Failed to disconnect session.';
              res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
              res.end(JSON.stringify({ success: false, error: disconnectError }));
              return;
            }

            const disconnected = await waitForSessionDisconnect(targetSession);
            if (!disconnected) {
              res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
              res.end(
                JSON.stringify({
                  success: false,
                  error:
                    'ADB reported disconnect, but the WiFi transport is still visible in adb devices.',
                }),
              );
              return;
            }

            const currentSerial = adbClient.getDeviceSerial();
            if (currentSerial && disconnectTargets.includes(currentSerial)) {
              adbClient.clearDevice();
            }

            const nextSessions = activeSessions.filter(
              (session) => getCanonicalSessionKey(session) !== targetSessionKey,
            );
            setAndTrackActiveSessions(nextSessions);
            pushDiagnostic('info', `Session disconnected successfully: ${sessionId}`);

            res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: true, sessionId, activeSessions: nextSessions }));
            return;
          }

          // USB / emulator disconnect: remove the session from the tracked
          // active sessions list and clear the active device if it matches.
          // We can't `adb disconnect` a USB device (that's WiFi-only), but
          // we can stop tracking it so the server no longer targets it.
          if (targetSession.transport === 'usb') {
            const targetSessionKey = getCanonicalSessionKey(targetSession);
            const currentSerial = adbClient.getDeviceSerial();
            if (
              currentSerial &&
              (currentSerial === targetSession.serial || currentSerial === targetSession.endpoint)
            ) {
              adbClient.clearDevice();
            }

            const nextSessions = activeSessions.filter(
              (session) => getCanonicalSessionKey(session) !== targetSessionKey,
            );
            setAndTrackActiveSessions(nextSessions);
            pushDiagnostic('info', `USB session removed from tracking: ${sessionId}`);

            res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: true, sessionId, activeSessions: nextSessions }));
            return;
          }

          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: false,
              error: 'Disconnect is supported only for WiFi and USB sessions.',
            }),
          );
          return;
        } catch {
          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: 'Invalid JSON payload.' }));
          return;
        }
      }

      if (req.method === 'POST' && pathname === '/control/session/reconnect') {
        try {
          const parsed = await parseJsonBody(req);
          const sessionId = String(parsed.id || '').trim();

          if (!sessionId) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Session id is required.' }));
            return;
          }

          const targetSession = activeSessions.find((session) => session.id === sessionId);
          if (!targetSession) {
            res.writeHead(404, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: `Session not found: ${sessionId}` }));
            return;
          }

          if (targetSession.transport === 'wifi') {
            const targetEndpoint = targetSession.endpoint || targetSession.serial;
            if (!targetEndpoint) {
              res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
              res.end(
                JSON.stringify({
                  success: false,
                  error: 'WiFi session has no endpoint/serial to reconnect.',
                }),
              );
              return;
            }

            const reconnectResult = await adbClient.connectWifi(targetEndpoint, 5000);
            if (!reconnectResult.success) {
              res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
              res.end(
                JSON.stringify({
                  success: false,
                  error: reconnectResult.error || 'Failed to reconnect session.',
                }),
              );
              return;
            }

            await refreshActiveSessionsHealth();
            const nextSessions = activeSessions.map<SetupActiveSession>((session) =>
              session.id === sessionId
                ? {
                    ...session,
                    state: 'connected',
                    online: true,
                    disconnectedManually: false,
                  }
                : session,
            );
            setAndTrackActiveSessions(nextSessions);
            pushDiagnostic('info', `Session reconnect requested: ${sessionId}`);

            res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: true, sessionId }));
            return;
          }

          // USB / emulator reconnect: ask the ADB server to reconnect offline
          // devices, then refresh the sessions list. This is useful when a USB
          // device shows as "offline" and needs to be reconnected by ADB.
          if (targetSession.transport === 'usb') {
            try {
              await adbClient.hostAdb(['reconnect', 'offline']);
            } catch {
              // Best effort — the device may already be online
            }

            // Give ADB a moment to process the reconnect
            await new Promise((resolve) => setTimeout(resolve, 1000));

            await refreshActiveSessionsHealth();

            // Re-detect devices and update sessions
            try {
              const devices = await adbClient.listDevices();
              const connected = devices.filter((device) => device.state === 'device');
              if (connected.length > 0) {
                setAndTrackActiveSessions(sessionsFromConnectedDevices(connected));
              }
            } catch {
              // ignore — refresh above already updated status
            }

            pushDiagnostic('info', `USB session reconnect requested: ${sessionId}`);

            res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: true, sessionId }));
            return;
          }

          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: false,
              error: 'Reconnect is supported only for WiFi and USB sessions.',
            }),
          );
          return;
        } catch {
          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: 'Invalid JSON payload.' }));
          return;
        }
      }

      if (req.method === 'POST' && pathname === '/control/session/kill') {
        try {
          const parsed = await parseJsonBody(req);
          const sessionId = String(parsed.id || '').trim();

          if (!sessionId) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Session id is required.' }));
            return;
          }

          const targetSession = activeSessions.find((session) => session.id === sessionId);
          if (!targetSession) {
            res.writeHead(404, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: `Session not found: ${sessionId}` }));
            return;
          }

          const targetSessionKey = getCanonicalSessionKey(targetSession);

          // For WiFi: forcefully disconnect via adb (same as disconnect but
          // semantically a "kill" — the user wants the session gone now).
          if (targetSession.transport === 'wifi') {
            const killTargets = Array.from(
              new Set(
                [targetSession.serial, targetSession.endpoint].filter(
                  (value): value is string => typeof value === 'string' && value.trim().length > 0,
                ),
              ),
            );

            for (const killTarget of killTargets) {
              try {
                // biome-ignore lint/performance/noAwaitInLoops: sequential best-effort disconnect
                await adbClient.disconnectWifi(killTarget);
              } catch {
                // Best effort — continue even if disconnect fails
              }
            }
          }

          // For USB: try `adb reconnect offline` to force ADB to drop the device
          if (targetSession.transport === 'usb') {
            try {
              await adbClient.hostAdb(['reconnect', 'offline']);
              await new Promise((resolve) => setTimeout(resolve, 500));
            } catch {
              // Best effort
            }
          }

          // Clear active device if it matches
          const currentSerial = adbClient.getDeviceSerial();
          if (
            currentSerial &&
            (currentSerial === targetSession.serial || currentSerial === targetSession.endpoint)
          ) {
            adbClient.clearDevice();
          }

          // Remove the session from tracking
          const nextSessions = activeSessions.filter(
            (session) => getCanonicalSessionKey(session) !== targetSessionKey,
          );
          setAndTrackActiveSessions(nextSessions);
          pushDiagnostic('info', `Session killed: ${sessionId}`);

          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true, sessionId, activeSessions: nextSessions }));
          return;
        } catch {
          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: 'Invalid JSON payload.' }));
          return;
        }
      }

      // Kill a session AND mark it as disconnectedManually so the auto-
      // detection loop won't re-add it when the device reappears in
      // `adb devices`. This is the "Zabij i nie łącz ponownie" button.
      if (req.method === 'POST' && pathname === '/control/session/kill-no-reconnect') {
        try {
          const parsed = await parseJsonBody(req);
          const sessionId = String(parsed.id || '').trim();

          if (!sessionId) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Session id is required.' }));
            return;
          }

          const targetSession = activeSessions.find((session) => session.id === sessionId);
          if (!targetSession) {
            res.writeHead(404, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: `Session not found: ${sessionId}` }));
            return;
          }

          const targetSessionKey = getCanonicalSessionKey(targetSession);

          // For WiFi: forcefully disconnect via adb (best-effort)
          if (targetSession.transport === 'wifi') {
            const killTargets = Array.from(
              new Set(
                [targetSession.serial, targetSession.endpoint].filter(
                  (value): value is string => typeof value === 'string' && value.trim().length > 0,
                ),
              ),
            );

            for (const killTarget of killTargets) {
              try {
                // biome-ignore lint/performance/noAwaitInLoops: sequential best-effort disconnect
                await adbClient.disconnectWifi(killTarget);
              } catch {
                // Best effort — continue even if disconnect fails
              }
            }
          }

          // For USB: try `adb reconnect offline` to force ADB to drop the device
          if (targetSession.transport === 'usb') {
            try {
              await adbClient.hostAdb(['reconnect', 'offline']);
              await new Promise((resolve) => setTimeout(resolve, 500));
            } catch {
              // Best effort
            }
          }

          // Clear active device if it matches
          const currentSerial = adbClient.getDeviceSerial();
          if (
            currentSerial &&
            (currentSerial === targetSession.serial || currentSerial === targetSession.endpoint)
          ) {
            adbClient.clearDevice();
          }

          // Keep the session in tracking but mark it as manually disconnected
          // (and offline) so the auto-detection loop skips it and doesn't
          // re-add the device when it reappears in `adb devices`.
          const nextSessions = activeSessions.map((session) =>
            getCanonicalSessionKey(session) === targetSessionKey
              ? {
                  ...session,
                  disconnectedManually: true,
                  online: false,
                  state: session.transport === 'wifi' ? 'pending' : session.state,
                }
              : session,
          );
          setAndTrackActiveSessions(nextSessions);
          pushDiagnostic('info', `Session killed and marked no-reconnect: ${sessionId}`);

          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true, sessionId, activeSessions: nextSessions }));
          return;
        } catch {
          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: 'Invalid JSON payload.' }));
          return;
        }
      }

      if (req.method === 'POST' && pathname === '/control/agent/disconnect') {
        try {
          const parsed = await parseJsonBody(req);
          const agentId = String(parsed.id || '').trim();

          if (!agentId) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Agent id is required.' }));
            return;
          }

          const sockets = agentSockets.get(agentId);
          if (sockets && sockets.length > 0) {
            for (const socket of sockets) {
              try {
                socket.destroy();
              } catch {
                // ignore
              }
            }
            agentSockets.delete(agentId);
          }

          realtimeAgents.delete(agentId);
          pushDiagnostic('info', `Agent disconnected manually: ${agentId}`);
          emitDiagnosticSnapshot();

          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({ success: true, agentId, aiAgents: getRealtimeAgentsSnapshot() }),
          );
          return;
        } catch {
          res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: false, error: 'Invalid JSON payload.' }));
          return;
        }
      }

      if (req.method === 'GET' && (pathname === '/status' || pathname === '/status/')) {
        await refreshActiveSessionsHealth();
        res.writeHead(200, {
          'Content-Type': 'application/json; charset=utf-8',
          'Cache-Control': 'no-store',
        });
        res.end(JSON.stringify(getDiagnosticsSnapshot()));
        return;
      }

      if (req.method === 'POST' && pathname === '/control/log/clear') {
        diagnosticsLog.splice(0, diagnosticsLog.length);
        emitDiagnosticSnapshot();
        res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
        res.end(JSON.stringify({ success: true }));
        return;
      }

      // ── Emulator (AVD) management ────────────────────────────────────
      const toErrorMessage = (error: unknown, fallback: string): string =>
        (error as { message?: string })?.message || fallback;

      // GET /emulators — list all configured AVDs, cross-referenced with
      // any currently running instances.
      if (req.method === 'GET' && pathname === '/emulators') {
        try {
          const adbExecutable = await adbClient.getAdbExecutablePath();
          const avds = await listAvds(adbExecutable);
          res.writeHead(200, {
            'Content-Type': 'application/json; charset=utf-8',
            'Cache-Control': 'no-store',
          });
          res.end(JSON.stringify({ success: true, avds }));
        } catch (error: unknown) {
          res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: false,
              error: toErrorMessage(error, 'Failed to list emulators'),
            }),
          );
        }
        return;
      }

      // GET /emulators/images — list available system images (installed + downloadable)
      if (req.method === 'GET' && pathname === '/emulators/images') {
        try {
          const images = await listSystemImages();
          res.writeHead(200, {
            'Content-Type': 'application/json; charset=utf-8',
            'Cache-Control': 'no-store',
          });
          res.end(JSON.stringify({ success: true, images }));
        } catch (error: unknown) {
          res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: false,
              error: toErrorMessage(error, 'Failed to list system images'),
            }),
          );
        }
        return;
      }

      // GET /emulators/devices — list available device profiles
      if (req.method === 'GET' && pathname === '/emulators/devices') {
        try {
          const devices = await listDevices();
          res.writeHead(200, {
            'Content-Type': 'application/json; charset=utf-8',
            'Cache-Control': 'no-store',
          });
          res.end(JSON.stringify({ success: true, devices }));
        } catch (error: unknown) {
          res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: false,
              error: toErrorMessage(error, 'Failed to list device profiles'),
            }),
          );
        }
        return;
      }

      // POST /emulators/images/install — install a system image (long-running)
      const emulatorInstallMatch = pathname.match(EMULATOR_IMAGES_INSTALL_ROUTE_RE);
      if (req.method === 'POST' && emulatorInstallMatch) {
        try {
          const parsed = await parseJsonBody(req);
          const imagePath = String(parsed.imagePath || '').trim();
          if (!imagePath) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: false,
                error: 'imagePath is required.',
              }),
            );
            return;
          }
          await installSystemImage(imagePath);
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true }));
        } catch (error: unknown) {
          res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: false,
              error: toErrorMessage(error, 'Failed to install system image'),
            }),
          );
        }
        return;
      }

      // POST /emulators — create a new AVD
      if (req.method === 'POST' && pathname === '/emulators') {
        try {
          const parsed = await parseJsonBody(req);
          const name = String(parsed.name || '').trim();
          const imagePath = String(parsed.imagePath || '').trim();
          const device = String(parsed.device || 'pixel_6').trim();
          if (!name || !imagePath) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: false,
                error: 'name and imagePath are required.',
              }),
            );
            return;
          }
          if (!AVD_NAME_VALIDATION_RE.test(name)) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: false,
                error: 'name must be non-empty and contain only letters, digits, "_", "-" or "."',
              }),
            );
            return;
          }
          await createAvd(name, imagePath, device);
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true }));
        } catch (error: unknown) {
          res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: false,
              error: toErrorMessage(error, 'Failed to create emulator'),
            }),
          );
        }
        return;
      }

      // POST /emulators/:name/start
      const emulatorStartMatch = pathname.match(EMULATOR_START_ROUTE_RE);
      if (req.method === 'POST' && emulatorStartMatch) {
        try {
          startAvd(decodeURIComponent(emulatorStartMatch[1]));
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true }));
        } catch (error: unknown) {
          res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: false,
              error: toErrorMessage(error, 'Failed to start emulator'),
            }),
          );
        }
        return;
      }

      // POST /emulators/:name/stop  { serial }
      const emulatorStopMatch = pathname.match(EMULATOR_STOP_ROUTE_RE);
      if (req.method === 'POST' && emulatorStopMatch) {
        try {
          const parsed = await parseJsonBody(req);
          const serial = String(parsed.serial || '').trim();
          if (!serial) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: false,
                error: 'serial is required to stop a running emulator.',
              }),
            );
            return;
          }
          const adbExecutable = await adbClient.getAdbExecutablePath();
          await stopAvd(adbExecutable, serial);
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true }));
        } catch (error: unknown) {
          res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: false,
              error: toErrorMessage(error, 'Failed to stop emulator'),
            }),
          );
        }
        return;
      }

      // POST /emulators/:name/rename  { newName }
      const emulatorRenameMatch = pathname.match(EMULATOR_RENAME_ROUTE_RE);
      if (req.method === 'POST' && emulatorRenameMatch) {
        try {
          const parsed = await parseJsonBody(req);
          const newName = String(parsed.newName || '').trim();
          if (!newName || !AVD_NAME_VALIDATION_RE.test(newName)) {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(
              JSON.stringify({
                success: false,
                error:
                  'newName must be non-empty and contain only letters, digits, "_", "-" or "."',
              }),
            );
            return;
          }
          await renameAvd(decodeURIComponent(emulatorRenameMatch[1]), newName);
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true }));
        } catch (error: unknown) {
          res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: false,
              error: toErrorMessage(error, 'Failed to rename emulator'),
            }),
          );
        }
        return;
      }

      // DELETE /emulators/:name
      const emulatorDeleteMatch = pathname.match(EMULATOR_DELETE_ROUTE_RE);
      if (req.method === 'DELETE' && emulatorDeleteMatch) {
        try {
          await deleteAvd(decodeURIComponent(emulatorDeleteMatch[1]));
          res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ success: true }));
        } catch (error: unknown) {
          res.writeHead(500, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(
            JSON.stringify({
              success: false,
              error: toErrorMessage(error, 'Failed to delete emulator'),
            }),
          );
        }
        return;
      }

      // Serve tool documentation markdown files
      // GET /tools/:name/docs?locale=en
      const docsMatch = pathname.match(TOOL_DOCS_ROUTE_RE);
      if (req.method === 'GET' && docsMatch) {
        const toolName = docsMatch[1];
        const searchParams = new URL(req.url || '/', `http://localhost`).searchParams;
        const locale = (searchParams.get('locale') || 'en').replace(NON_ALPHA_RE, '');
        const DOCS_DIR = path.join(PROJECT_ROOT, 'docs', 'tools');
        const tryPaths = [
          path.join(DOCS_DIR, locale, `${toolName}.md`),
          path.join(DOCS_DIR, 'en', `${toolName}.md`),
        ];
        let content: string | null = null;
        for (const p of tryPaths) {
          try {
            // biome-ignore lint/performance/noAwaitInLoops: sequential file lookup returns first match
            content = await fs.readFile(p, 'utf-8');
            break;
          } catch {
            // try next
          }
        }
        if (content !== null) {
          res.writeHead(200, {
            'Content-Type': 'text/markdown; charset=utf-8',
            'Cache-Control': 'no-store',
          });
          res.end(content);
        } else {
          res.writeHead(404, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ error: 'Documentation not found', tool: toolName }));
        }
        return;
      }

      // Serve the project README.md (or a localized variant) so the admin UI
      // "About" section can render valuable app documentation.
      // GET /readme          → English README (default)
      // GET /readme?lang=pl  → Polish README (README.pl.md), falls back to English
      if (req.method === 'GET' && pathname === '/readme') {
        const readmeSearchParams = new URL(req.url || '/', `http://localhost`).searchParams;
        const langParam = readmeSearchParams.get('lang');
        const supportedLocales = [
          'en',
          'pl',
          'de',
          'fr',
          'es',
          'pt',
          'ru',
          'zh',
          'ja',
          'ko',
          'ar',
          'hi',
        ];
        const lang = langParam && supportedLocales.includes(langParam) ? langParam : 'en';

        // Try localized README first (e.g. README.pl.md), fall back to README.md
        const localizedPath = lang !== 'en' ? path.join(PROJECT_ROOT, `README.${lang}.md`) : null;
        const readmePath = localizedPath
          ? existsSync(localizedPath)
            ? localizedPath
            : path.join(PROJECT_ROOT, 'README.md')
          : path.join(PROJECT_ROOT, 'README.md');

        try {
          const content = await fs.readFile(readmePath, 'utf-8');
          res.writeHead(200, {
            'Content-Type': 'text/markdown; charset=utf-8',
            'Cache-Control': 'no-store',
          });
          res.end(content);
        } catch {
          res.writeHead(404, { 'Content-Type': 'application/json; charset=utf-8' });
          res.end(JSON.stringify({ error: 'README not found' }));
        }
        return;
      }

      res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
      res.end('Not found');
    });

    socketServer = new SocketIOServer(setupServer, {
      path: '/socket.io',
      transports: ['websocket'],
      cors: {
        origin: '*',
      },
    });

    socketServer.on('connection', (socket) => {
      socket.emit('diagnostic-snapshot', getDiagnosticsSnapshot());
      if (diagnosticsLog.length > 0) {
        for (const line of diagnosticsLog) {
          socket.emit('diagnostic-log', { line, ts: Date.now() });
        }
      }
    });

    // ── Live Preview (scrcpy) WebSocket bridge ─────────────────────────
    // Raw `ws` server (kept separate from Socket.IO) at /live-preview?serial=...
    // Streams H.264 Annex B video packets to the browser as binary frames,
    // and accepts touch/back input as JSON text frames.
    const livePreviewWss = new WebSocketServer({ noServer: true });

    setupServer.on('upgrade', (upgradeReq, socket, head) => {
      const { pathname, searchParams } = new URL(upgradeReq.url || '/', 'http://localhost');
      if (pathname !== '/live-preview') return; // let Socket.IO (or others) handle it
      const serial = searchParams.get('serial');
      if (!serial) {
        socket.destroy();
        return;
      }
      livePreviewWss.handleUpgrade(upgradeReq, socket, head, (ws) => {
        void handleLivePreviewConnection(ws, serial);
      });
    });

    async function handleLivePreviewConnection(ws: WebSocket, serial: string): Promise<void> {
      const sendJson = (payload: unknown) => {
        if (ws.readyState === ws.OPEN) ws.send(JSON.stringify(payload));
      };

      try {
        const adb = await adbClient.createAdbForSerial(serial);
        const session = await scrcpySessionManager.start(serial, adb);

        session.on('metadata', (metadata: { codec: number; width: number; height: number }) => {
          sendJson({ type: 'metadata', ...metadata });
        });
        session.on('resize', (size: { width: number; height: number }) => {
          sendJson({ type: 'resize', ...size });
        });
        session.on(
          'video',
          (packet: { type: 'configuration' | 'data'; data: Uint8Array; keyframe?: boolean }) => {
            if (ws.readyState !== ws.OPEN) return;
            const header = Buffer.from([
              packet.type === 'configuration' ? 0 : 1,
              packet.keyframe ? 1 : 0,
            ]);
            ws.send(Buffer.concat([header, Buffer.from(packet.data)]));
          },
        );
        session.on('error', (error: unknown) => {
          sendJson({
            type: 'error',
            message: (error as { message?: string })?.message || String(error),
          });
        });
        session.on('closed', () => {
          sendJson({ type: 'closed' });
          if (ws.readyState === ws.OPEN || ws.readyState === ws.CONNECTING) ws.close();
        });

        ws.on('message', (data, isBinary) => {
          if (isBinary) return;
          try {
            const message = JSON.parse(String(data)) as {
              type?: string;
            } & Partial<LivePreviewTouchInput>;
            if (
              message.type === 'touch' &&
              message.action &&
              typeof message.x === 'number' &&
              typeof message.y === 'number'
            ) {
              void session.injectTouch({ action: message.action, x: message.x, y: message.y });
            } else if (message.type === 'back') {
              void session.injectBack();
            }
          } catch {
            // ignore malformed input messages
          }
        });

        ws.on('close', () => {
          void scrcpySessionManager.stop(serial);
        });
      } catch (error: unknown) {
        sendJson({
          type: 'error',
          message: (error as { message?: string })?.message || 'Failed to start live preview',
        });
        ws.close();
      }
    }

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

    try {
      writeFileSync(DASHBOARD_PORT_FILE, String(localPort), 'utf8');
    } catch (error: unknown) {
      const err = error as { message?: string };
      console.error(
        `[WARN] Could not write dashboard port file "${DASHBOARD_PORT_FILE}": ${err.message || 'unknown error'}`,
      );
    }

    if (process.env.ANDROID_MCP_DISABLE_AUTO_UI) {
      pushDiagnostic('info', 'Auto-UI launch disabled by ANDROID_MCP_DISABLE_AUTO_UI.');
    } else {
      const opened = await launchElectronUI(setupUrl);

      if (opened) {
        pushDiagnostic('info', `Launched Electron UI dashboard: ${setupUrl}`);
      } else {
        pushDiagnostic('warn', `Could not auto-open UI. Open manually: ${setupUrl}`);
      }
    }

    updateSetupStatus('waiting-choice', 'info', 'Czekam na wybór transportu (USB/WiFi).');

    // Non-blocking startup scan: detect already-connected devices before the
    // wizard waits for user input. This covers the case where the user enabled
    // Wireless Debugging on the phone before starting the server (phone shows
    // "Currently connected" in Wireless Debugging settings).
    void (async () => {
      try {
        const startupDevices = await adbClient.listDevices();
        const startupConnected = startupDevices.filter((d) => d.state === 'device');
        if (startupConnected.length > 0) {
          pushDiagnostic(
            'info',
            `Startup scan: wykryto ${startupConnected.length} połączone urządzenie ADB: ${startupConnected.map((d) => d.serial).join(', ')}`,
          );
          setAndTrackActiveSessions(sessionsFromConnectedDevices(startupConnected, 'detected'));
          return;
        }
        // No devices — check mDNS for _adb-tls-connect services
        const startupMdns = await adbClient.listMdnsServices();
        const startupConnectServices = startupMdns.filter(
          (s) => s.type === '_adb-tls-connect._tcp' && Boolean(s.endpoint),
        );
        if (startupConnectServices.length === 0) return;
        pushDiagnostic(
          'info',
          `Startup scan: znaleziono ${startupConnectServices.length} usługę/_adb-tls-connect mDNS: ${startupConnectServices.map((s) => s.endpoint).join(', ')}. Próba auto-połączenia...`,
        );
        lastMdnsAutoConnectAttemptMs = Date.now();
        for (const service of startupConnectServices) {
          // biome-ignore lint/performance/noAwaitInLoops: sequential connect attempts with result checks
          const result = await adbClient.connectWifi(service.endpoint, 5000);
          if (!result.success) {
            pushDiagnostic(
              'info',
              `Startup scan: Połączenie z ${service.endpoint} nieudane: ${result.error || 'unknown'}`,
            );
            continue;
          }
          const devicesAfter = await adbClient.listDevices();
          const connectedAfter = devicesAfter.filter((d) => d.state === 'device');
          if (connectedAfter.length > 0) {
            pushDiagnostic(
              'info',
              `Startup scan: Połączono z ${service.endpoint}. Rejestruję sesje.`,
            );
            setAndTrackActiveSessions(sessionsFromConnectedDevices(connectedAfter, 'detected'));
            return;
          }
        }
      } catch {
        // Best-effort startup scan — ignore errors
      }
    })();

    // Start the heartbeat immediately so that mDNS probing continues in the
    // background even when the startup scan found nothing. Without this the
    // first probe only runs when the React UI polls /status (up to tens of
    // seconds later). The heartbeat is a no-op if sessions are later set by
    // setAndTrackActiveSessions (which calls startActiveSessionsHeartbeat again).
    startActiveSessionsHeartbeat();

    pushDiagnostic('info', 'Awaiting transportPromise resolution...');

    const transportChoice = await transportPromise;
    pushDiagnostic('info', `transportPromise resolved: ${transportChoice}`);

    if (transportChoice === 'usb') {
      updateSetupStatus(
        'waiting-connect-endpoint',
        'info',
        'Krok 2 (USB): Podłącz telefon przewodem i kliknij przycisk Connect.',
      );
      let lastHandledUsbRequest = 0;
      let usbAttempt = 0;

      while (true) {
        // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
        const usbConfirmed = await waitForUsbConnectRequest(lastHandledUsbRequest);

        lastHandledUsbRequest = usbConfirmed;
        usbAttempt += 1;

        updateSetupStatus(
          'pairing',
          'info',
          `Próba USB #${usbAttempt}: Wykonuję komendy ADB dla połączenia USB...`,
        );
        pushDiagnostic('info', `USB retry #${usbAttempt}: uruchamiam adb start-server.`);
        const startServerResult = await adbClient.startServer();
        if (!startServerResult.success) {
          updateSetupStatus(
            'waiting-connect-endpoint',
            'warn',
            `Próba USB #${usbAttempt}: ADB start-server failed: ${startServerResult.error || 'unknown error'}. Popraw problem i kliknij Connect ponownie.`,
          );
          continue;
        }

        pushDiagnostic('info', `USB retry #${usbAttempt}: przełączam transport adb usb.`);
        const forceUsbResult = await adbClient.forceUsbMode();
        if (!forceUsbResult.success) {
          updateSetupStatus(
            'waiting-connect-endpoint',
            'warn',
            `Próba USB #${usbAttempt}: ADB usb failed: ${forceUsbResult.error || 'unknown error'}. Kliknij Connect ponownie.`,
          );
          continue;
        }

        pushDiagnostic(
          'info',
          `USB retry #${usbAttempt}: czekam na urządzenie (adb wait-for-device)...`,
        );
        const waitForDeviceResult = await adbClient.waitForDevice(60000);
        if (!waitForDeviceResult.success) {
          updateSetupStatus(
            'waiting-connect-endpoint',
            'warn',
            `Próba USB #${usbAttempt}: USB wait-for-device failed: ${waitForDeviceResult.error || 'unknown error'}. Kliknij Connect ponownie.`,
          );
          continue;
        }

        const connected = await adbClient.getConnectedDevice();
        if (!connected) {
          updateSetupStatus(
            'waiting-connect-endpoint',
            'warn',
            `Próba USB #${usbAttempt}: ADB nie wykrył aktywnego urządzenia USB po wait-for-device. Kliknij Connect ponownie.`,
          );
          continue;
        }

        adbClient.setDevice(connected.serial);
        updateSetupStatus(
          'completed',
          'info',
          `Połączenie USB gotowe: ${connected.serial}${connected.model ? ` (${connected.model})` : ''}.`,
        );
        const usbEmulator = isEmulatorByMetadata(connected);
        setAndTrackActiveSessions([
          {
            id: `usb:${connected.serial}`,
            transport: 'usb',
            state: 'connected',
            source: 'wizard',
            label: connected.model ? `${connected.model} (${connected.serial})` : connected.serial,
            serial: connected.serial,
            online: true,
            isEmulator: usbEmulator,
          },
        ]);
        keepWebUiActive = true;

        await new Promise((resolve) => setTimeout(resolve, 700));
        return null;
      }

      // Unreachable: loop intentionally waits without global timeout.
    }

    updateSetupStatus(
      'waiting-pairing-method',
      'info',
      'Wybrano WiFi. Czekam na metodę parowania (QR / ręczna).',
    );
    pushDiagnostic('info', 'Awaiting methodPromise resolution...');

    const pairingMethod = await methodPromise;
    pushDiagnostic('info', `methodPromise resolved: ${pairingMethod}`);

    let pairingAddress: string | undefined;
    let pairingCode: string | undefined;

    let effectivePairingMethod: PairingMethodChoice = pairingMethod;

    if (effectivePairingMethod === 'qr') {
      const pairingDiscoveryTimeoutMs = 120000;
      updateSetupStatus(
        'discovering-pairing-endpoint',
        'info',
        `Skanuję mDNS dla usługi QR: ${qrPayload.serviceName}`,
      );
      pushDiagnostic(
        'info',
        `QR pairing diagnostics: service=${qrPayload.serviceName}, timeoutMs=${pairingDiscoveryTimeoutMs}, pollIntervalMs=1000`,
      );

      const pairingDiscoveryResult = await discoverPairingEndpointWithRetry(
        adbClient,
        qrPayload.serviceName,
        {
          timeoutMs: pairingDiscoveryTimeoutMs,
          pollIntervalMs: 1000,
          shouldAbort: () => selectedPairingMethod === 'manual',
          onPollLog: (line) => pushDiagnostic('info', line),
        },
      );

      if (pairingDiscoveryResult.status === 'switched-to-manual') {
        effectivePairingMethod = 'manual';
        updateSetupStatus(
          'pairing',
          'info',
          'Przełączono z QR na ręczne parowanie podczas skanowania mDNS. Czekam na IP/PORT/KOD.',
        );
      } else if (pairingDiscoveryResult.status === 'timeout') {
        const connected = await adbClient.getConnectedDevice();
        const connectedWifiSerial = connected?.serial?.includes(':') ? connected.serial : undefined;

        if (connectedWifiSerial) {
          pairingAddress = connectedWifiSerial;
          suggestedConnectAddress = connectedWifiSerial;
          showConnectStep = false;
          highlightConnectManual = false;
          pushDiagnostic(
            'warn',
            `QR pairing endpoint not found, but active WiFi session detected: ${connectedWifiSerial}. Skipping pair step.`,
          );
          updateSetupStatus(
            'pairing',
            'warn',
            `Nie wykryto endpointu QR, ale urządzenie jest już połączone przez WiFi (${connectedWifiSerial}). Pomijam adb pair.`,
          );
        } else {
          const mdnsSnapshot = await adbClient.listMdnsServices();
          const pairingServices = mdnsSnapshot
            .filter((service) => service.type === '_adb-tls-pairing._tcp')
            .map((service) => `${service.name} -> ${service.endpoint}`)
            .slice(0, 8);
          pushDiagnostic(
            'warn',
            `QR pairing endpoint not found. mDNS pairing services snapshot (${pairingServices.length}/${mdnsSnapshot.length} total services): ${pairingServices.length > 0 ? pairingServices.join(' | ') : 'none'}`,
          );
          updateSetupStatus(
            'error',
            'warn',
            'Nie wykryto endpointu parowania QR w czasie oczekiwania.',
          );
          socketServer?.close();
          setupServer.close();
          return null;
        }
      } else {
        const pairingEndpoint = pairingDiscoveryResult.endpoint;
        pairingAddress = pairingEndpoint;
        pairingCode = qrPayload.password;
        updateSetupStatus(
          'pairing',
          'info',
          `Wykryto endpoint parowania: ${pairingEndpoint}. Uruchamiam adb pair...`,
        );
        const pairResult = await adbClient.pairWifi(pairingEndpoint, qrPayload.password);

        if (!pairResult.success) {
          pushDiagnostic(
            'warn',
            `QR pairing command failed for ${pairingEndpoint}: ${pairResult.error || 'unknown error'}`,
          );
          updateSetupStatus(
            'error',
            'warn',
            `QR pairing failed: ${pairResult.error || 'unknown error'}`,
          );
          socketServer?.close();
          setupServer.close();
          return null;
        }

        pushDiagnostic('info', `QR pairing successful: ${pairResult.output || 'OK'}`);
      }
    }

    if (effectivePairingMethod === 'manual') {
      updateSetupStatus('pairing', 'info', 'Wybrano ręczne parowanie. Czekam na IP/PORT/KOD.');
      pushDiagnostic('info', 'Awaiting manualPairPromise resolution...');

      const manualPairConfig = await manualPairPromise;
      pushDiagnostic(
        'info',
        `manualPairPromise resolved: pairingAddress=${manualPairConfig.pairingAddress || '<empty>'}, codeLength=${manualPairConfig.pairingCode?.length || 0}`,
      );

      if (!manualPairConfig.pairingAddress || !manualPairConfig.pairingCode) {
        updateSetupStatus('error', 'warn', 'Niekompletne dane ręcznego parowania.');
        socketServer?.close();
        setupServer.close();
        return null;
      }

      pairingAddress = manualPairConfig.pairingAddress;
      pairingCode = manualPairConfig.pairingCode;

      pushDiagnostic('info', `Executing manual adb pair for endpoint ${pairingAddress}...`);

      const pairResult = await adbClient.pairWifi(pairingAddress, pairingCode);
      if (!pairResult.success) {
        pushDiagnostic(
          'warn',
          `Manual pairing command failed for ${pairingAddress}: ${pairResult.error || 'unknown error'}`,
        );
        updateSetupStatus(
          'error',
          'warn',
          `Manual pairing failed: ${pairResult.error || 'unknown error'}`,
        );
        socketServer?.close();
        setupServer.close();
        return null;
      }

      pushDiagnostic('info', `Manual pairing successful: ${pairResult.output || 'OK'}`);
    }

    if (pairingAddress) {
      if (!suggestedConnectAddress) {
        const host = extractHost(pairingAddress);
        updateSetupStatus(
          'discovering-connect-endpoint',
          'info',
          `Szukam endpointu _adb-tls-connect dla hosta ${host} (retry do 15s)...`,
        );
        const connectResolution = await resolveConnectEndpointAfterPairing(
          adbClient,
          pairingAddress,
          {
            discoveryTimeoutMs: 15000,
            discoveryPollIntervalMs: 1000,
            onMdnsFallback: (snapshot) => {
              pushDiagnostic(
                'warn',
                'mDNS nie zwrócił endpointu connect w limicie czasu. Uruchamiam fallback: skan znanych portów ADB WiFi.',
              );
              pushDiagnostic('warn', snapshot);
            },
            onMdnsValidationFail: (endpoint, error) => {
              pushDiagnostic(
                'warn',
                `mDNS zwróciło endpoint ${endpoint} ale połączenie odrzucone (${error}). Uruchamiam fallback: skan znanych portów ADB WiFi.`,
              );
            },
          },
        );
        suggestedConnectAddress = connectResolution.endpoint || undefined;
        if (suggestedConnectAddress) {
          showConnectStep = false;
          pushDiagnostic(
            'info',
            connectResolution.source === 'known-port-scan'
              ? `Connect endpoint resolved by known-port scan: ${suggestedConnectAddress}`
              : `Suggested connect endpoint: ${suggestedConnectAddress}`,
          );
        } else {
          showConnectStep = true;
          pushDiagnostic(
            'warn',
            'Nie udało się automatycznie wykryć endpointu connect. Wpisz ręcznie IP/PORT w kroku 4.',
          );
        }
      } else {
        showConnectStep = false;
        pushDiagnostic('info', `Using already-connected WiFi endpoint: ${suggestedConnectAddress}`);
      }
    } else {
      showConnectStep = true;
    }

    highlightConnectManual = showConnectStep;
    updateSetupStatus(
      showConnectStep ? 'waiting-manual-fallback' : 'waiting-connect-endpoint',
      showConnectStep ? 'warn' : 'info',
      showConnectStep
        ? 'Krok 4: Podaj końcowe IP/PORT połączenia i zatwierdź przyciskiem.'
        : 'Automatycznie wykryto endpoint connect. Finalizuję połączenie...',
    );
    pushDiagnostic('info', 'Awaiting connectPromise resolution...');

    const connectConfig = await connectPromise;
    pushDiagnostic(
      'info',
      `connectPromise resolved: ${connectConfig?.connectAddress || '<empty>'}`,
    );

    const connectAddress = connectConfig?.connectAddress;
    if (!connectAddress) {
      updateSetupStatus('error', 'warn', 'Nie podano końcowego Connect IP/PORT.');
      socketServer?.close();
      setupServer.close();
      return null;
    }

    highlightConnectManual = false;
    showConnectStep = false;
    updateSetupStatus(
      'completed',
      'info',
      'Wizard setup completed. Kontynuuję uruchamianie serwera MCP.',
    );
    setAndTrackActiveSessions([
      {
        id: `wifi:${connectAddress}`,
        transport: 'wifi',
        state: 'pending',
        source: 'wizard',
        label: `WiFi ${connectAddress}`,
        endpoint: connectAddress,
        online: false,
      },
    ]);
    keepWebUiActive = true;

    await new Promise((resolve) => setTimeout(resolve, 700));

    const finalConfig: StartupWifiConfig = {
      pairingAddress,
      pairingCode,
      connectAddress,
      alreadyPaired: true,
    };

    return finalConfig;
  } catch (error: unknown) {
    const err = error as { message?: string };
    console.error(`[ERROR] QR pairing setup failed: ${err.message || 'unknown error'}`);
    return null;
  } finally {
    if (!keepWebUiActive) {
      stopActiveSessionsHeartbeat();
      terminalMirrorSink = previousTerminalMirrorSink;
      startupSessionReporter = null;
      diagnosticsSnapshotBroadcaster = null;
      diagnosticsSnapshotBroadcasterImmediate = null;
    }
  }
}

/**
 * Resolves the WiFi connection/pairing configuration for startup, combining
 * CLI arguments, environment variables, and interactive wizard results.
 * @param adbClient - The AdbClient to use for device discovery.
 * @returns The resolved startup WiFi config, or `null` if none is needed.
 */
async function getStartupWifiConfig(adbClient: AdbClient): Promise<StartupWifiConfig | null> {
  const cli = getCliWifiConfig();
  const cliPairingAddress = cli.pairingAddress || composeAddress(cli.pairingIp, cli.pairingPort);
  const cliConnectAddress = cli.connectAddress || composeAddress(cli.connectIp, cli.connectPort);

  const startupPromptFlag = process.env.ADB_WIFI_STARTUP_PROMPT?.trim().toLowerCase();
  const startupPromptDisabled =
    startupPromptFlag === '0' ||
    startupPromptFlag === 'false' ||
    startupPromptFlag === 'no' ||
    startupPromptFlag === 'off';
  const startupPromptEnabled = !startupPromptDisabled;

  if (!startupPromptEnabled && (cliPairingAddress || cli.pairingCode || cliConnectAddress)) {
    return {
      pairingAddress: cliPairingAddress,
      pairingCode: cli.pairingCode,
      connectAddress: cliConnectAddress,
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

  if (!startupPromptEnabled) {
    if (composedPairingAddress || envPairingCode || composedConnectAddress) {
      return {
        pairingAddress: composedPairingAddress,
        pairingCode: envPairingCode,
        connectAddress: composedConnectAddress,
      };
    }

    return null;
  }

  console.error(
    '\n[SETUP] Android WiFi startup setup will open in Electron app (QR + manual 5 fields).',
  );
  return runQrPairingSetup(adbClient);
}

/**
 * Initializes and verifies the ADB connection at startup. Checks server
 * reachability, cleans up stale connections, and optionally connects to a
 * WiFi device if startup configuration is provided.
 */
// biome-ignore lint/complexity/noExcessiveCognitiveComplexity: ADB startup verification with device discovery, WiFi connect, and wizard fallback
async function verifyAdbSetup(): Promise<void> {
  const adb = getAdbClient();

  // Check if ADB server is reachable (but don't block opening startup wizard).
  let adbReachable = await adb.verifyAdb();
  if (!adbReachable) {
    console.error('[WARN] ADB server is not reachable right now. Startup wizard will still open.');
    console.error(
      '[WARN] Start ADB daemon and keep this wizard open to continue pairing/connection.',
    );
  } else {
    console.error('[INFO] ADB verified');

    const cleanupResult = await adb.cleanupStaleConnections();
    if (cleanupResult.success) {
      console.error(`[INFO] ADB stale cleanup completed (${cleanupResult.output || 'ok'})`);
      if (cleanupResult.error) {
        console.error(`[WARN] ADB stale cleanup warnings: ${cleanupResult.error}`);
      }
    } else {
      console.error(`[WARN] ADB stale cleanup failed: ${cleanupResult.error || 'unknown error'}`);
    }
  }

  // Optional WiFi pairing/connection bootstrap (env or interactive via /dev/tty).
  const startupWifi = await getStartupWifiConfig(adb);

  // Re-check after startup wizard opened/completed, because daemon may become available in the meantime.
  if (!adbReachable) {
    adbReachable = await adb.verifyAdb();
    if (!adbReachable) {
      console.error('[WARN] ADB server is still unreachable after startup wizard stage.');
      return;
    }

    console.error('[INFO] ADB became reachable. Continuing startup verification.');
  }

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
          const resolution = await resolveConnectEndpointAfterPairing(adb, pairingAddress, {
            discoveryTimeoutMs: 15000,
            discoveryPollIntervalMs: 1000,
            onMdnsFallback: (snapshot) => {
              console.error(
                '[WARN] Could not auto-discover connect endpoint from mDNS after pairing. Trying known-port scan...',
              );
              console.error(`[WARN] ${snapshot}`);
            },
            onMdnsValidationFail: (endpoint, error) => {
              console.error(
                `[WARN] mDNS endpoint ${endpoint} failed validation (${error}). Trying known-port scan...`,
              );
            },
          });

          if (resolution.endpoint) {
            connectAddress = resolution.endpoint;
            console.error(
              resolution.source === 'known-port-scan'
                ? `[INFO] Connect endpoint resolved by known-port scan: ${connectAddress}`
                : `[INFO] Auto-discovered connect endpoint: ${connectAddress}`,
            );
          } else {
            console.error(
              '[WARN] Could not auto-discover connect endpoint after pairing (retry timeout reached).',
            );
          }
        }
      } else {
        console.error(`[WARN] Pairing failed: ${pairResult.error || 'unknown error'}`);
      }
    }

    if (!connectAddress && pairingHost) {
      const resolution = await resolveConnectEndpointAfterPairing(
        adb,
        pairingAddress || pairingHost,
        {
          discoveryTimeoutMs: 10000,
          discoveryPollIntervalMs: 1000,
          onMdnsFallback: (snapshot) => {
            console.error(
              '[WARN] Connect endpoint still missing after retry. Trying known-port scan...',
            );
            console.error(`[WARN] ${snapshot}`);
          },
          onMdnsValidationFail: (endpoint, error) => {
            console.error(
              `[WARN] mDNS endpoint ${endpoint} failed validation (${error}). Trying known-port scan...`,
            );
          },
        },
      );

      if (resolution.endpoint) {
        connectAddress = resolution.endpoint;
        console.error(
          resolution.source === 'known-port-scan'
            ? `[INFO] Connect endpoint resolved by known-port scan: ${connectAddress}`
            : `[INFO] Connect endpoint resolved after retry: ${connectAddress}`,
        );
      } else {
        console.error('[WARN] Known-port scan did not find a working connect endpoint.');
      }
    }

    if (connectAddress) {
      console.error(`[INFO] Attempting to connect to device via WiFi: ${connectAddress}`);
      const connectResult = await adb.connectWifi(connectAddress);

      if (connectResult.success) {
        console.error(`[INFO] WiFi connection established: ${connectResult.output}`);
        const validated = await validateConnectedDeviceState(adb, connectAddress);
        if (validated) {
          startupSessionReporter?.([
            {
              id: `wifi:${connectAddress}`,
              transport: 'wifi',
              state: 'connected',
              source: 'wizard',
              label: `WiFi ${connectAddress}`,
              endpoint: connectAddress,
              serial: adb.getDeviceSerial(),
            },
          ]);
          return;
        }

        console.error(
          '[WARN] Post-connect validation failed; will continue with USB fallback checks.',
        );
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
    const startupEmulator = isEmulatorByMetadata(device);
    startupSessionReporter?.([
      {
        id: `usb:${device.serial}`,
        transport: 'usb',
        state: 'connected',
        source: 'detected',
        label: device.model ? `${device.model} (${device.serial})` : device.serial,
        serial: device.serial,
        isEmulator: startupEmulator,
      },
    ]);
  } else {
    console.error(
      '[WARN] No devices connected. Connect a device with USB debugging enabled or configure ADB WiFi startup values.',
    );
  }
}

/** Returns the first non-empty trimmed string from the given values, or `undefined`. */
function getFirstNonEmptyString(...values: unknown[]): string | undefined {
  for (const value of values) {
    if (typeof value !== 'string') continue;
    const trimmed = value.trim();
    if (trimmed) return trimmed;
  }
  return undefined;
}

/**
 * Extracts agent identity (id and label) from an MCP request's metadata,
 * falling back to environment variables and defaults.
 * @param request - The MCP request object with optional params/meta.
 * @returns `{ id, label }` identifying the calling agent.
 */
function extractAgentInfoFromRequest(request: { params?: unknown; method?: string }): {
  id: string;
  label: string;
} {
  const params =
    request.params && typeof request.params === 'object'
      ? (request.params as Record<string, unknown>)
      : {};

  const meta =
    params._meta && typeof params._meta === 'object'
      ? (params._meta as Record<string, unknown>)
      : params.meta && typeof params.meta === 'object'
        ? (params.meta as Record<string, unknown>)
        : {};

  const args =
    params.arguments && typeof params.arguments === 'object'
      ? (params.arguments as Record<string, unknown>)
      : {};

  const agentId =
    getFirstNonEmptyString(
      meta.agentId,
      meta.clientId,
      meta.sessionId,
      meta.requestId,
      args.agentId,
      process.env.MCP_AGENT_ID,
    ) || DEFAULT_AGENT_ID;

  const agentLabel =
    getFirstNonEmptyString(
      meta.agentName,
      meta.clientName,
      meta.userAgent,
      args.agentName,
      process.env.MCP_AGENT_NAME,
    ) || DEFAULT_AGENT_LABEL;

  return { id: agentId, label: agentLabel };
}

/** Populates the realtime tool catalog from the registry (called once at startup). */
function initializeRealtimeToolCatalog(): void {
  const tools = listTools();
  for (const tool of tools) {
    ensureRealtimeTool(tool.name, tool.description);
  }
}

/** JSON-RPC 2.0 id type (string, number, or null). */
type JsonRpcId = string | number | null;

/** A JSON-RPC 2.0 request object. */
interface JsonRpcRequest {
  jsonrpc?: string;
  id?: JsonRpcId;
  method?: string;
  params?: unknown;
}

/** A JSON-RPC 2.0 response object. */
interface JsonRpcResponse {
  jsonrpc: '2.0';
  id: JsonRpcId;
  result?: unknown;
  error?: {
    code: number;
    message: string;
    data?: unknown;
  };
}

/**
 * Converts a tool result object into MCP content blocks (text and/or image).
 * @param result - The raw result from tool execution.
 * @returns Array of content blocks for the MCP response.
 */
function createToolResultContent(
  result: object,
): Array<{ type: string; text?: string; data?: string; mimeType?: string }> {
  const resultObj = result as Record<string, unknown>;
  const hasImage =
    resultObj.success === true &&
    typeof resultObj.base64 === 'string' &&
    typeof resultObj.mimeType === 'string' &&
    (resultObj.mimeType as string).startsWith('image/');

  if (hasImage) {
    const textSummary = Object.fromEntries(
      Object.entries(resultObj).filter(([k]) => k !== 'base64'),
    );

    return [
      { type: 'text', text: JSON.stringify(textSummary, null, 2) },
      { type: 'image', data: resultObj.base64 as string, mimeType: resultObj.mimeType as string },
    ];
  }

  return [
    {
      type: 'text',
      text: JSON.stringify(result, null, 2),
    },
  ];
}

/**
 * Executes a tool by name for an MCP request, wrapping the result in MCP content blocks.
 * @param toolName - The MCP tool name to execute.
 * @param args - Arguments object from the MCP request.
 * @param requestForAgentMeta - The raw request (used to extract agent identity).
 * @returns MCP-formatted response with content blocks.
 */
async function executeToolForMcp(
  toolName: string,
  args: unknown,
  requestForAgentMeta: { params?: unknown; method?: string },
): Promise<{ content: Array<{ type: string; text?: string; data?: string; mimeType?: string }> }> {
  const startedAt = Date.now();
  const agent = extractAgentInfoFromRequest(requestForAgentMeta);

  console.error(
    `[DEBUG][MCP] call_tool received name=${toolName} agent=${agent.label}(${agent.id})`,
  );

  try {
    const result = await executeTool(
      toolName,
      args && typeof args === 'object' ? (args as Record<string, unknown>) : {},
      {
        agentId: agent.id,
        agentLabel: agent.label,
      },
    );

    const elapsedMs = Date.now() - startedAt;
    console.error(
      `[DEBUG][MCP] call_tool completed name=${toolName} agent=${agent.label}(${agent.id}) elapsedMs=${elapsedMs}`,
    );

    return {
      content: createToolResultContent(result),
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    const elapsedMs = Date.now() - startedAt;
    const stack = error instanceof Error ? error.stack : undefined;
    console.error(
      `[ERROR][MCP] call_tool failed name=${toolName} agent=${agent.label}(${agent.id}) elapsedMs=${elapsedMs} message=${err.message || 'unknown error'}`,
    );
    if (stack) {
      console.error(`[ERROR][MCP] stack for ${toolName}:\n${stack}`);
    }

    if (err.message?.startsWith('Unknown tool:')) {
      throw new McpError(ErrorCode.MethodNotFound, `Unknown tool: ${toolName}`);
    }

    throw new McpError(ErrorCode.InternalError, err.message || 'Tool execution failed');
  }
}

/**
 * Handles a JSON-RPC request over the TCP bridge, dispatching `tools/list`
 * and `tools/call` methods. Returns `null` for notifications (no response expected).
 * @param request - The parsed JSON-RPC request.
 * @returns A JSON-RPC response, or `null` for notifications.
 */
async function handleJsonRpcRequest(request: JsonRpcRequest): Promise<JsonRpcResponse | null> {
  const method = typeof request.method === 'string' ? request.method : '';

  // Notifications do not expect responses.
  if (method.startsWith('notifications/')) {
    return null;
  }

  const id: JsonRpcId = request.id ?? null;

  if (!method) {
    return {
      jsonrpc: '2.0',
      id,
      error: {
        code: -32600,
        message: 'Invalid Request: missing method',
      },
    };
  }

  try {
    if (method === 'initialize') {
      return {
        jsonrpc: '2.0',
        id,
        result: {
          protocolVersion: '2024-11-05',
          capabilities: {
            tools: {},
          },
          serverInfo: {
            name: SERVER_NAME,
            version: SERVER_VERSION,
          },
        },
      };
    }

    if (method === 'tools/list') {
      const toolDefs = getToolDefinitions();
      return {
        jsonrpc: '2.0',
        id,
        result: {
          tools: toolDefs.map((tool) => ({
            name: tool.name,
            description: loadToolDescriptionFromMd(tool.name, tool.description),
            inputSchema: tool.inputSchema,
          })),
        },
      };
    }

    if (method === 'tools/call') {
      const params =
        request.params && typeof request.params === 'object'
          ? (request.params as Record<string, unknown>)
          : {};

      const name = typeof params.name === 'string' ? params.name.trim() : '';
      if (!name) {
        return {
          jsonrpc: '2.0',
          id,
          error: {
            code: -32602,
            message: 'Invalid params: tool name is required',
          },
        };
      }

      const result = await executeToolForMcp(name, params.arguments, {
        method,
        params,
      });

      return {
        jsonrpc: '2.0',
        id,
        result,
      };
    }

    return {
      jsonrpc: '2.0',
      id,
      error: {
        code: -32601,
        message: `Method not found: ${method}`,
      },
    };
  } catch (error: unknown) {
    const err = error as { code?: number; message?: string; data?: unknown };
    const code = Number.isInteger(err.code) ? (err.code as number) : -32603;
    return {
      jsonrpc: '2.0',
      id,
      error: {
        code,
        message: err.message || 'Internal error',
        data: err.data,
      },
    };
  }
}

/**
 * Returns the MCP TCP bridge port from the `MCP_PORT` env var.
 * Defaults to `7333` when unset; returns `null` when set to `0` (disabled).
 * @returns The port number, or `null` to disable the TCP bridge.
 */
function getMcpTcpPortFromEnv(): number | null {
  const raw = process.env.MCP_PORT?.trim();
  if (!raw) return 7333;
  const parsed = Number(raw);
  if (parsed === 0) {
    return null;
  }
  if (!Number.isInteger(parsed) || parsed < 1 || parsed > 65535) {
    console.error(`[WARN] Ignoring invalid MCP_PORT='${raw}'. Expected integer in range 1-65535.`);
    return 7333;
  }
  return parsed;
}

/**
 * Starts the MCP TCP JSON-RPC bridge server if `MCP_PORT` is configured.
 * @returns The started net.Server, or `null` if the TCP bridge is disabled.
 */
function startMcpTcpServerIfConfigured(): net.Server | null {
  const tcpPort = getMcpTcpPortFromEnv();
  if (!tcpPort) {
    return null;
  }

  const tcpServer = net.createServer((socket) => {
    socket.setEncoding('utf8');
    let buffer = '';

    const send = (payload: JsonRpcResponse): void => {
      try {
        socket.write(`${JSON.stringify(payload)}\n`);
      } catch {
        // Socket may already be closed; ignore.
      }
    };

    const cleanupSocket = (): void => {
      for (const [id, sockets] of agentSockets.entries()) {
        const index = sockets.indexOf(socket);
        if (index !== -1) {
          sockets.splice(index, 1);
          if (sockets.length === 0) {
            agentSockets.delete(id);
          }
        }
      }
    };
    socket.on('close', cleanupSocket);
    socket.on('end', cleanupSocket);
    socket.on('error', cleanupSocket);

    // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: TCP bridge protocol parsing with framing and message dispatch
    socket.on('data', (chunk: string) => {
      buffer += chunk;

      while (true) {
        const newlineIndex = buffer.indexOf('\n');
        if (newlineIndex === -1) break;

        const rawLine = buffer.slice(0, newlineIndex).trim();
        buffer = buffer.slice(newlineIndex + 1);

        if (!rawLine) continue;

        let request: JsonRpcRequest;
        try {
          const parsed = JSON.parse(rawLine) as unknown;
          if (!parsed || typeof parsed !== 'object') {
            send({
              jsonrpc: '2.0',
              id: null,
              error: {
                code: -32600,
                message: 'Invalid Request',
              },
            });
            continue;
          }
          request = parsed as JsonRpcRequest;
        } catch {
          send({
            jsonrpc: '2.0',
            id: null,
            error: {
              code: -32700,
              message: 'Parse error',
            },
          });
          continue;
        }

        // Register the socket for this agent
        const agent = extractAgentInfoFromRequest({
          params: request.params,
          method: request.method,
        });
        if (agent?.id) {
          const sockets = agentSockets.get(agent.id) || [];
          if (!sockets.includes(socket)) {
            sockets.push(socket);
            agentSockets.set(agent.id, sockets);
          }
        }

        void handleJsonRpcRequest(request)
          .then((response) => {
            if (response) {
              send(response);
            }
          })
          .catch((error: unknown) => {
            const err = error as { message?: string };
            send({
              jsonrpc: '2.0',
              id: request.id ?? null,
              error: {
                code: -32603,
                message: err.message || 'Internal error',
              },
            });
          });
      }
    });
  });

  tcpServer.on('error', (error: unknown) => {
    const err = error as { message?: string };
    console.error(`[ERROR] MCP TCP server error: ${err.message || 'unknown error'}`);
  });

  tcpServer.listen(tcpPort, '127.0.0.1', () => {
    console.error(`[INFO] MCP TCP server listening on 127.0.0.1:${tcpPort}`);
  });

  return tcpServer;
}

const TOOL_DOCS_DIR = path.join(PROJECT_ROOT, 'docs', 'tools');

/**
 * Load tool description from markdown file.
 * Strips markdown formatting to return plain text suitable for MCP clients.
 * Falls back to the inline description if the MD file is not found.
 */
function loadToolDescriptionFromMd(toolName: string, fallback: string): string {
  const tryPaths = [path.join(TOOL_DOCS_DIR, 'en', `${toolName}.md`)];
  for (const p of tryPaths) {
    try {
      // Use sync read since this is called at server startup
      const content: string = readFileSync(p, 'utf-8');
      // Extract the short description line (first non-empty line after the H1)
      const lines = content.split('\n');
      let afterH1 = false;
      for (const line of lines) {
        if (!afterH1) {
          if (line.startsWith('# ')) {
            afterH1 = true;
          }
          continue;
        }
        const trimmed = line.trim();
        if (trimmed && !trimmed.startsWith('#')) {
          return trimmed;
        }
      }
      return fallback;
    } catch {
      // file not found, try next
    }
  }
  return fallback;
}

/**
 * Creates and configures the MCP Server instance with tool-list and tool-call
 * request handlers. Tool descriptions are loaded from markdown docs when available.
 * @returns A configured MCP Server.
 */
function createServer(): Server {
  const server = new Server(
    {
      name: SERVER_NAME,
      version: SERVER_VERSION,
    },
    {
      capabilities: {
        tools: {},
      },
    },
  );

  // Handle list_tools request
  server.setRequestHandler(ListToolsRequestSchema, async () => {
    const toolDefs = getToolDefinitions();

    return {
      tools: toolDefs.map((tool) => ({
        name: tool.name,
        description: loadToolDescriptionFromMd(tool.name, tool.description),
        inputSchema: tool.inputSchema,
      })),
    };
  });

  // Handle call_tool request
  server.setRequestHandler(CallToolRequestSchema, async (request) => {
    const { name, arguments: args } = request.params;
    return executeToolForMcp(name, args, request as { params?: unknown; method?: string });
  });

  return server;
}

/**
 * Main entry point. Initializes the realtime tool catalog, sets up activity
 * and progress reporters, optionally connects to a WiFi device, starts the
 * MCP server over stdio (and optionally TCP), and serves the admin dashboard.
 */
async function main(): Promise<void> {
  console.error('='.repeat(50));
  console.error(`${SERVER_NAME} v${SERVER_VERSION}`);
  console.error('Android MCP Server with UIAutomator2 UI Automation');
  console.error('='.repeat(50));

  initializeRealtimeToolCatalog();
  setToolActivityReporter((event) => {
    updateRealtimeUsage(event);
  });
  setToolProgressReporter((event) => {
    // Fix: don't let a late progress event override the 'completed' state (race-condition)
    const existingEntry = toolProgressMap.get(event.invocationId);
    if (existingEntry?.stage === 'completed') return;

    const existingCleanupTimer = toolProgressCleanupTimers.get(event.invocationId);
    if (existingCleanupTimer) {
      clearTimeout(existingCleanupTimer);
      toolProgressCleanupTimers.delete(event.invocationId);
    }

    toolProgressMap.set(event.invocationId, {
      invocationId: event.invocationId,
      toolName: event.toolName,
      stage: event.stage,
      transferredBytes: event.transferredBytes,
      totalBytes: event.totalBytes,
      startedAt: event.startedAt,
    });
    diagnosticsSnapshotBroadcaster?.();
  });

  // Create and start the MCP server first (do not block initialize on startup wizard)
  const server = createServer();
  const tcpServer = startMcpTcpServerIfConfigured();
  tcpServerRef = tcpServer;
  const transport = new StdioServerTransport();

  console.error('[INFO] Starting MCP server on stdio...');

  await server.connect(transport);

  console.error('[INFO] Server connected and ready');
  if (tcpServer) {
    console.error('[INFO] TCP MCP bridge is ready');
  }

  // Run startup ADB/WiFi setup in background so MCP handshake is never blocked.
  void verifyAdbSetup().catch((error: unknown) => {
    const err = error as { message?: string };
    console.error(
      `[WARN] Startup ADB setup failed in background: ${err.message || 'unknown error'}`,
    );
  });
}

// Run the server
main().catch((error) => {
  console.error('[FATAL] Server error:', error);
  process.exit(1);
});
