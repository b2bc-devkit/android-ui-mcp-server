import { execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { getDiscovery, type HostDiscovery } from './helpers.js';

/**
 * Device provisioning + a persistent MCP client for the device e2e suite.
 *
 * The suite is deterministic by construction:
 * - one device is selected once per run (a booted emulator is started when
 *   no device is connected but an AVD exists);
 * - the test app is reinstalled and force-stopped before the suite, and
 *   individual tests reset the app to a known screen before interacting;
 * - every assertion waits on device state (window focus, element presence,
 *   page content) instead of sleeping fixed intervals.
 */

function sdkRoot(): string | null {
  const candidates = [
    process.env.ANDROID_HOME,
    process.env.ANDROID_SDK_ROOT,
    process.platform === 'win32'
      ? path.join(process.env.LOCALAPPDATA ?? '', 'Android', 'Sdk')
      : null,
    process.platform === 'darwin'
      ? path.join(os.homedir(), 'Library', 'Android', 'sdk')
      : path.join(os.homedir(), 'Android', 'Sdk'),
  ].filter((entry): entry is string => Boolean(entry));
  for (const candidate of candidates) {
    if (existsSync(path.join(candidate, 'platform-tools'))) return candidate;
  }
  return null;
}

export function adbBinary(): string | null {
  const exe = process.platform === 'win32' ? 'adb.exe' : 'adb';
  const sdk = sdkRoot();
  if (sdk) {
    const candidate = path.join(sdk, 'platform-tools', exe);
    if (existsSync(candidate)) return candidate;
  }
  // Fall back to PATH resolution.
  const dirs = (process.env.PATH ?? '').split(path.delimiter);
  for (const dir of dirs) {
    const candidate = path.join(dir, exe);
    if (existsSync(candidate)) return candidate;
  }
  return null;
}

export function emulatorBinary(): string | null {
  const exe = process.platform === 'win32' ? 'emulator.exe' : 'emulator';
  const sdk = sdkRoot();
  if (sdk) {
    const candidate = path.join(sdk, 'emulator', exe);
    if (existsSync(candidate)) return candidate;
  }
  return null;
}

/// Coverage tracking file — one invoked tool name per line. Playwright
/// restarts workers after hard failures, which resets in-memory module
/// state (and would silently drop every tool invoked before the restart);
/// the file survives whatever the worker lifecycle does.
export function coverageFile(): string {
  return path.join(os.tmpdir(), 'android-mcp-e2e-coverage.txt');
}

export function resetCoverageFile(): void {
  try {
    writeFileSync(coverageFile(), '');
  } catch {
    // best-effort — the coverage test reports what it finds
  }
}

function trackToolCall(name: string): void {
  try {
    appendFileSync(coverageFile(), `${name}\n`);
  } catch {
    // never let tracking break the actual call
  }
}

export function readCoverage(): Set<string> {
  try {
    const lines = readFileSync(coverageFile(), 'utf8').split('\n');
    return new Set(lines.map((line) => line.trim()).filter((line) => line.length > 0));
  } catch {
    return new Set();
  }
}

export function adb(args: string[], timeoutMs = 30_000): string {
  const binary = adbBinary();
  if (!binary) throw new Error('adb not found — install the Android SDK platform-tools');
  try {
    return execFileSync(binary, args, {
      encoding: 'utf8',
      timeout: timeoutMs,
      stdio: ['ignore', 'pipe', 'pipe'],
    }).trim();
  } catch (error) {
    const stderr = (error as { stderr?: string }).stderr ?? '';
    throw new Error(`adb ${args.join(' ')} failed: ${stderr || (error as Error).message}`, {
      cause: error,
    });
  }
}

export interface DeviceInfo {
  serial: string;
  booted: boolean;
}

/// List connected, fully-booted devices. Devices still booting are reported
/// as not booted so callers can wait instead of racing the system server.
export function listDevices(): DeviceInfo[] {
  const out = adb(['devices']);
  return out
    .split('\n')
    .slice(1)
    .map((line) => line.trim())
    .filter((line) => line.length > 0 && line.endsWith('\tdevice'))
    .map((line) => {
      const serial = line.split('\t')[0];
      let booted = false;
      try {
        booted = adb(['-s', serial, 'shell', 'getprop', 'sys.boot_completed'], 10_000) === '1';
      } catch {
        booted = false;
      }
      return { serial, booted };
    });
}

/// Pick the device the suite runs on. When nothing is connected but the SDK
/// knows at least one AVD, boot the first emulator and wait for boot
/// completion — that keeps the suite useful on a fresh machine while staying
/// deterministic (same choice every time). Returns null when no device can
/// be made available; callers skip with an explicit reason.
export async function ensureDevice(bootTimeoutMs = 180_000): Promise<string | null> {
  const connected = listDevices().filter((device) => device.booted);
  if (connected.length > 0) {
    // Prefer emulators — the suite exercises destructive operations
    // (install/uninstall, wifi toggling) that should not hit a physical
    // phone the developer happens to have plugged in.
    const emulator = connected.find((device) => device.serial.startsWith('emulator-'));
    return (emulator ?? connected[0]).serial;
  }

  const emulator = emulatorBinary();
  if (!emulator) return null;
  let avds: string[] = [];
  try {
    avds = execFileSync(emulator, ['-list-avds'], { encoding: 'utf8', timeout: 15_000 })
      .split('\n')
      .map((line) => line.trim())
      .filter((line) => line.length > 0);
  } catch {
    return null;
  }
  if (avds.length === 0) return null;

  console.log(`[e2e-device] no device connected — booting AVD "${avds[0]}"`);
  // Spawn detached so the emulator outlives this helper call.
  const { spawn } = await import('node:child_process');
  const proc = spawn(emulator, ['-avd', avds[0], '-no-snapshot-save'], {
    detached: true,
    stdio: 'ignore',
  });
  proc.unref();

  const start = Date.now();
  for (;;) {
    const booted = listDevices().find((device) => device.booted && device.serial.startsWith('emulator-'));
    if (booted) return booted.serial;
    if (Date.now() - start > bootTimeoutMs) return null;
    // oxlint-disable-next-line no-await-in-loop -- intentional polling loop
    await new Promise((resolve) => setTimeout(resolve, 2_000));
  }
}

/// A persistent MCP-over-TCP client with id-matched responses and per-call
/// timeouts. Unlike the batch-oriented `mcpCall` helper, this client stays
/// connected for the whole spec and correlates responses by id, which the
/// concurrent host now genuinely requires (replies can arrive out of order).
export class McpDeviceClient {
  private socket: net.Socket | null = null;
  private buffer = '';
  private nextId = 1;
  private pending = new Map<
    number,
    { resolve: (value: Record<string, unknown>) => void; reject: (error: Error) => void; timer: NodeJS.Timeout }
  >();

  async connect(discovery: HostDiscovery = getDiscovery()): Promise<void> {
    const socket = new net.Socket();
    socket.setNoDelay(true);
    socket.setEncoding('utf8');
    this.socket = socket;

    await new Promise<void>((resolve, reject) => {
      const onError = (error: Error) => reject(error);
      socket.once('error', onError);
      socket.connect(discovery.port, '127.0.0.1', () => {
        socket.off('error', onError);
        const hello = {
          type: 'android-mcp-proxy',
          protocolVersion: discovery.protocolVersion,
          pid: discovery.pid,
          instanceId: discovery.instanceId,
          token: discovery.token,
        };
        socket.write(`${JSON.stringify(hello)}\n`);
      });

      socket.on('data', (chunk: string) => {
        this.buffer += chunk;
        const lines = this.buffer.split('\n');
        this.buffer = lines.pop() ?? '';
        for (const line of lines) {
          const trimmed = line.trim();
          if (!trimmed) continue;
          let parsed: Record<string, unknown>;
          try {
            parsed = JSON.parse(trimmed) as Record<string, unknown>;
          } catch {
            continue;
          }
          if (parsed.ok === true && parsed.protocolVersion !== undefined) {
            // Handshake reply — kick off initialize.
            resolve();
            continue;
          }
          const id = parsed.id;
          if (typeof id === 'number' && this.pending.has(id)) {
            const entry = this.pending.get(id);
            if (!entry) continue;
            this.pending.delete(id);
            clearTimeout(entry.timer);
            entry.resolve(parsed);
          }
        }
      });
      socket.on('close', () => {
        for (const entry of this.pending.values()) {
          clearTimeout(entry.timer);
          entry.reject(new Error('MCP connection closed'));
        }
        this.pending.clear();
      });
    });

    // MCP initialize handshake.
    await this.rpc('initialize', {
      protocolVersion: '2024-11-05',
      clientInfo: { name: 'device-e2e' },
    });
    // Initialized notification — fire and forget.
    this.socket?.write(
      `${JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' })}\n`,
    );
  }

  private rpc(
    method: string,
    params: Record<string, unknown>,
    timeoutMs = 30_000,
  ): Promise<Record<string, unknown>> {
    const id = this.nextId;
    this.nextId += 1;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`MCP ${method} timed out after ${timeoutMs}ms`));
      }, timeoutMs);
      this.pending.set(id, { resolve, reject, timer });
      this.socket?.write(`${JSON.stringify({ jsonrpc: '2.0', id, method, params })}\n`);
    });
  }

  /// Call a tool and return its parsed JSON payload. Records the tool name
  /// for the coverage assertion.
  async callTool<T = Record<string, unknown>>(
    name: string,
    args: Record<string, unknown> = {},
    timeoutMs = 30_000,
  ): Promise<T & { success?: boolean; error?: string }> {
    trackToolCall(name);
    const response = await this.rpc('tools/call', { name, arguments: args }, timeoutMs);
    if (response.error) {
      return { success: false, error: JSON.stringify(response.error) } as T & {
        success?: boolean;
        error?: string;
      };
    }
    const result = response.result as
      | { content?: Array<{ text?: string }>; isError?: boolean }
      | undefined;
    const text = result?.content?.[0]?.text ?? '{}';
    try {
      return JSON.parse(text) as T & { success?: boolean; error?: string };
    } catch {
      return { success: result?.isError !== true, raw: text } as unknown as T & {
        success?: boolean;
        error?: string;
      };
    }
  }

  async listTools(): Promise<string[]> {
    const response = await this.rpc('tools/list', {});
    const result = response.result as { tools?: Array<{ name: string }> } | undefined;
    return (result?.tools ?? []).map((tool) => tool.name).toSorted();
  }


  close(): void {
    this.socket?.destroy();
    this.socket = null;
  }
}
