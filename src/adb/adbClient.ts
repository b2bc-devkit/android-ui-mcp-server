/**
 * ADB Client - yume-chan ADB backend
 */

import { randomBytes } from 'node:crypto';
import { existsSync, promises as fsPromises } from 'node:fs';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as os from 'node:os';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as path from 'node:path';
import { type Adb, AdbServerClient } from '@yume-chan/adb';
import { AdbServerNodeTcpConnector } from '@yume-chan/adb-server-node-tcp';
import { ReadableStream as AdbReadableStream } from '@yume-chan/stream-extra';
import { execa } from 'execa';
import { getDownloadedAdbPath } from './adbDownloader.js';
import { type AdbDaemonLauncher, createDefaultAdbDaemonLauncher } from './daemonLauncher.js';

/** Represents a device known to the ADB server. */
export interface AdbDevice {
  serial: string;
  state: string;
  product?: string;
  model?: string;
  device?: string;
}

// ─── Emulator detection ─────────────────────────────────────────────────────

/**
 * Heuristic patterns that reliably identify Android emulators from device
 * metadata available via `adb devices -l` (no shell round-trip needed).
 *
 * - Serial: `emulator-NNNN` (e.g. `emulator-5554`) — the canonical ADB
 *   convention for emulator consoles.
 * - Product: `sdk_*`, `google_sdk_*`, `sdk_phone*`, `sdk_gphone*`, `aosp_*`
 *   — standard AVD product codes.
 * - Model: `sdk_*`, `google_sdk_*`, `Pixel *` combined with `sdk` product,
 *   `Android SDK built for x86*`.
 * - Device: `generic*`, `ranchu` — the QEMU/ranchu virtual platform IDs.
 */
const EMULATOR_SERIAL_RE = /^emulator-\d+$/i;
const EMULATOR_PRODUCT_RE = /^(sdk_|google_sdk_|sdk_phone|sdk_gphone|aosp_|emulator)/i;
const EMULATOR_MODEL_RE = /^(sdk_|google_sdk_|android sdk built for|emulator)/i;
const EMULATOR_DEVICE_RE = /^(generic|ranchu)/i;

const SPLIT_CRLF_RE = /\r?\n/;
const MDNS_SERVICE_LINE_RE = /^(\S+)\s+(_adb-tls-(?:pairing|connect)\._tcp\.?)(?:\s+|\t+)(\S+)$/i;
const TRAILING_DOT_RE = /\.$/;
const ADB_TLS_PAIRING_SUFFIX_RE = /\._adb-tls-pairing\._tcp\.?$/i;
const LOCAL_SUFFIX_RE = /\.local\.?$/i;
const NETSTAT_LISTENING_PID_RE = /LISTENING\s+(\d+)\s*$/;
const ADB_EXE_PID_RE = /"adb\.exe","(\d+)"/i;
const DIGITS_ONLY_RE = /^\d+$/;
const SS_PID_RE = /pid=(\d+)/;
const CONNECTED_TO_RE = /connected to|already connected/i;
const PAIRED_SUCCESS_RE = /successfully paired|already paired/i;
const INSTALL_SUCCESS_RE = /\bSuccess\b/i;
const PHYSICAL_SIZE_RE = /Physical size: (\d+)x(\d+)/;
const OVERRIDE_SIZE_RE = /Override size: (\d+)x(\d+)/;

/**
 * Fast, zero-round-trip emulator check based purely on device metadata
 * (serial, product, model, device) returned by `adb devices -l`.
 *
 * Detection layers (checked in order, short-circuits on first match):
 * 1. **Serial**: `emulator-NNNN` (e.g. `emulator-5554`) — the canonical
 *    ADB convention for emulator consoles. This alone is 100% reliable.
 * 2. **Product**: `sdk_*`, `google_sdk_*`, `sdk_phone*`, `sdk_gphone*`,
 *    `aosp_*` — standard AVD product codes.
 * 3. **Model**: `sdk_*`, `google_sdk_*`, `Android SDK built for x86*`.
 * 4. **Device**: `generic*`, `ranchu` — QEMU/ranchu virtual platform IDs.
 *
 * @param device - The device to check.
 * @returns `true` if the device metadata strongly suggests an emulator.
 */
export function isEmulatorByMetadata(device: {
  serial: string;
  product?: string;
  model?: string;
  device?: string;
}): boolean {
  if (EMULATOR_SERIAL_RE.test(device.serial)) return true;
  if (device.product && EMULATOR_PRODUCT_RE.test(device.product)) return true;
  if (device.model && EMULATOR_MODEL_RE.test(device.model)) return true;
  if (device.device && EMULATOR_DEVICE_RE.test(device.device)) return true;
  return false;
}

/** Standard result envelope returned by most AdbClient methods. */
export interface AdbResult {
  success: boolean;
  output?: string;
  error?: string;
}

/** An mDNS-advertised ADB service (pairing or connect). */
export interface MdnsService {
  name: string;
  type: string;
  endpoint: string;
}

/** Payload for Android Wireless Debugging QR-code pairing. */
export interface WifiQrPairingPayload {
  serviceName: string;
  password: string;
  qrPayload: string;
}

/**
 * Parses `adb mdns services` CLI output into a list of mDNS services.
 * @param output - Raw stdout/stderr from `adb mdns services`.
 * @returns Deduplicated array of discovered services.
 */
export function parseMdnsServicesFromCliOutput(output: string): MdnsService[] {
  const lines = String(output || '')
    .split(SPLIT_CRLF_RE)
    .map((line) => line.trim())
    .filter((line) => line.length > 0);

  const services: MdnsService[] = [];

  for (const line of lines) {
    // Typical formats observed across adb versions:
    // 1) "<name> <type> <endpoint>"
    // 2) "<name>\t<type>\t<endpoint>"
    // where type is like _adb-tls-pairing._tcp or _adb-tls-connect._tcp
    const match = line.match(MDNS_SERVICE_LINE_RE);
    if (!match) {
      continue;
    }

    const name = match[1];
    const type = match[2].replace(TRAILING_DOT_RE, '');
    const endpoint = match[3].replace(TRAILING_DOT_RE, '');
    services.push({ name, type, endpoint });
  }

  const seen = new Set<string>();
  return services.filter((service) => {
    const key = `${service.name}|${service.type}|${service.endpoint}`.toLowerCase();
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}

/** Selector that pins an operation to a specific device serial. */
type DeviceSelector = { serial: string };

/** Returns the ADB server host from `ADB_SERVER_HOST` env var, defaulting to `127.0.0.1`. */
function getServerHost(): string {
  const host = process.env.ADB_SERVER_HOST?.trim();
  return host || '127.0.0.1';
}

/** Returns the ADB server port from `ADB_SERVER_PORT` env var, defaulting to `5037`. */
function getServerPort(): number {
  const raw = Number(process.env.ADB_SERVER_PORT ?? '5037');
  if (Number.isFinite(raw) && raw >= 1 && raw <= 65535) {
    return Math.floor(raw);
  }
  return 5037;
}

/**
 * Normalizes a bare IP/hostname into a `host:port` address, appending the
 * default ADB port `5555` when no port is present.
 * @param address - IP or `host:port` string.
 * @returns Normalized `host:port` address.
 */
export function normalizeAddress(address: string): string {
  const trimmed = address.trim();
  if (!trimmed) return trimmed;
  return trimmed.includes(':') ? trimmed : `${trimmed}:5555`;
}

/**
 * Returns `true` if the given serial is an mDNS TLS transport serial
 * (i.e. contains `_adb-tls-connect._tcp` or `_adb-tls-pairing._tcp`).
 * @param value - The serial string to check.
 */
export function isMdnsTransportSerial(value: string): boolean {
  const normalized = String(value || '')
    .trim()
    .toLowerCase();
  return (
    normalized.includes('._adb-tls-connect._tcp') || normalized.includes('._adb-tls-pairing._tcp')
  );
}

/**
 * Normalizes a WiFi disconnect target: mDNS serials are kept as-is, while
 * plain addresses are normalized via {@link normalizeAddress}.
 * @param target - The serial or address to normalize.
 * @returns The normalized disconnect target.
 */
export function normalizeWifiDisconnectTarget(target: string): string {
  const trimmed = String(target || '').trim();
  if (!trimmed) return trimmed;
  return isMdnsTransportSerial(trimmed) ? trimmed : normalizeAddress(trimmed);
}

/**
 * Decodes mDNS escape sequences (octal `\NNN` and backslash escapes) in a
 * service name.
 * @param value - The escaped mDNS string.
 * @returns The decoded string.
 */
export function decodeMdnsEscapes(value: string): string {
  return value
    .replace(/\\([0-7]{3})/g, (_full, octal: string) => {
      const code = Number.parseInt(octal, 8);
      if (Number.isNaN(code)) return _full;
      return String.fromCharCode(code);
    })
    .replace(/\\(.)/g, '$1');
}

export function normalizeMdnsServiceName(value: string): string {
  let normalized = decodeMdnsEscapes(
    String(value || '')
      .trim()
      .toLowerCase(),
  );

  normalized = normalized.replace(ADB_TLS_PAIRING_SUFFIX_RE, '');
  normalized = normalized.replace(LOCAL_SUFFIX_RE, '');
  normalized = normalized.replace(TRAILING_DOT_RE, '');

  return normalized;
}

function toErrorMessage(error: unknown, fallback: string): string {
  const err = error as { message?: string };
  return err?.message || fallback;
}

export function isRecoverablePairingError(message: string): boolean {
  const normalized = String(message || '').toLowerCase();
  return (
    normalized.includes('unable to start pairing client') ||
    normalized.includes('protocol fault') ||
    normalized.includes("couldn't read status message") ||
    normalized.includes('failed to start pairing')
  );
}

async function readStreamToBuffer(stream: AdbReadableStream<Uint8Array>): Promise<Buffer> {
  const reader = stream.getReader();
  const chunks: Buffer[] = [];

  try {
    while (true) {
      // biome-ignore lint/performance/noAwaitInLoops: sequential stream reading required
      const { value, done } = await reader.read();
      if (done) break;
      if (value) {
        chunks.push(Buffer.from(value));
      }
    }
  } finally {
    reader.releaseLock();
  }

  return Buffer.concat(chunks);
}

const TRANSFER_CHUNK_SIZE = 65536; // 64 KB chunks for progress tracking

function bufferToChunkedReadableStream(
  buffer: Uint8Array,
  onProgress?: (transferred: number, total: number) => void,
): AdbReadableStream<Uint8Array> {
  const total = buffer.length;
  let offset = 0;

  return new AdbReadableStream<Uint8Array>({
    pull(controller) {
      if (offset >= total) {
        controller.close();
        return;
      }
      const end = Math.min(offset + TRANSFER_CHUNK_SIZE, total);
      const chunk = buffer.subarray(offset, end);
      controller.enqueue(chunk);
      offset = end;
      onProgress?.(offset, total);
    },
  });
}

async function tryReadServerString(
  connection: Awaited<ReturnType<AdbServerClient['createConnection']>>,
): Promise<string> {
  try {
    return await connection.readString();
  } catch {
    return '';
  }
}

/**
 * High-level ADB client wrapping the yume-chan ADB library.
 *
 * Provides device management, shell execution, file transfer, WiFi
 * pairing/connect, mDNS discovery, screenshots, and UI hierarchy dumping.
 * Uses a singleton `AdbServerClient` internally and auto-starts the ADB
 * daemon when connecting to localhost:5037.
 */
export class AdbClient {
  private deviceSerial?: string;
  private static serverClientInstance: AdbServerClient | null = null;
  private static serverStartInFlight: Promise<boolean> | null = null;
  private static daemonLauncher: AdbDaemonLauncher = createDefaultAdbDaemonLauncher();

  /**
   * Creates a new AdbClient optionally pinned to a specific device serial.
   * @param deviceSerial - Optional serial to pin all operations to.
   */
  constructor(deviceSerial?: string) {
    this.deviceSerial = deviceSerial;
  }

  private getServerClient(): AdbServerClient {
    if (!AdbClient.serverClientInstance) {
      AdbClient.serverClientInstance = new AdbServerClient(
        new AdbServerNodeTcpConnector({
          host: getServerHost(),
          port: getServerPort(),
        }),
      );
    }

    return AdbClient.serverClientInstance;
  }

  private resetServerClient(): void {
    AdbClient.serverClientInstance = null;
  }

  private canAutoStartLocalServer(): boolean {
    const host = getServerHost();
    const port = getServerPort();
    const normalizedHost = host.toLowerCase();
    const isLocalHost =
      normalizedHost === '127.0.0.1' || normalizedHost === 'localhost' || normalizedHost === '::1';
    return isLocalHost && port === 5037;
  }

  /**
   * Synchronous version of {@link getAdbExecutablePath} — returns the
   * configured executable path without resolving bare names via
   * `where`/`which`. Use this when you need a synchronous value (e.g. in
   * session metadata); use {@link getAdbExecutablePath} for the full
   * resolved path in UI display.
   */
  getAdbExecutableSync(): string {
    return this.getAdbExecutable();
  }

  /** Returns the ADB server host (from `ADB_SERVER_HOST` env var, default `127.0.0.1`). */
  getServerHost(): string {
    return getServerHost();
  }

  /** Returns the ADB server port (from `ADB_SERVER_PORT` env var, default `5037`). */
  getServerPort(): number {
    return getServerPort();
  }

  /**
   * Best-effort lookup of the OS process ID (PID) listening on the ADB
   * server port. Returns `null` when the PID cannot be determined.
   *
   * On Windows uses `netstat -ano`; on Unix uses `lsof -i` (falling back
   * to `ss -tlnp`). Both are non-fatal — any error returns `null`.
   */
  async getServerPid(): Promise<number | null> {
    const port = getServerPort();
    try {
      if (process.platform === 'win32') {
        // Strategy 1: netstat -ano to find the PID listening on our port
        // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
        const result = await execa('netstat', ['-ano', '-p', 'tcp'], { reject: false });
        const lines = String(result.stdout || '').split('\n');
        for (const line of lines) {
          // Match lines like "  TCP    127.0.0.1:5037    0.0.0.0:0    LISTENING    12345"
          const match = line.match(NETSTAT_LISTENING_PID_RE);
          if (match && line.includes(`:${port}`)) {
            return Number(match[1]);
          }
        }

        // Strategy 2: fallback — find the adb.exe process via tasklist
        // (less precise, but works when netstat output format is unexpected)
        // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
        const taskResult = await execa(
          'tasklist',
          ['/FI', 'IMAGENAME eq adb.exe', '/FO', 'CSV', '/NH'],
          { reject: false },
        );
        const taskLines = String(taskResult.stdout || '')
          .split('\n')
          .filter(Boolean);
        if (taskLines.length > 0) {
          // CSV format: "adb.exe","12345","Console","1","12,345 K"
          const csvMatch = taskLines[0].match(ADB_EXE_PID_RE);
          if (csvMatch) return Number(csvMatch[1]);
        }
        return null;
      }

      // Unix: try lsof first, then ss
      try {
        // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
        const lsofResult = await execa('lsof', ['-i', `tcp:${port}`, '-t', '-sTCP:LISTEN'], {
          reject: false,
        });
        const pid = String(lsofResult.stdout || '')
          .trim()
          .split('\n')[0];
        if (pid && DIGITS_ONLY_RE.test(pid)) return Number(pid);
      } catch {
        /* lsof not available */
      }

      // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
      const ssResult = await execa('ss', ['-tlnp'], { reject: false });
      const ssLines = String(ssResult.stdout || '').split('\n');
      for (const line of ssLines) {
        const portMatch = line.match(`:${port}\\b`);
        const pidMatch = line.match(SS_PID_RE);
        if (portMatch && pidMatch) return Number(pidMatch[1]);
      }
      return null;
    } catch {
      return null;
    }
  }

  private getAdbExecutable(): string {
    // 1. Explicit env var override — highest priority
    const configured = process.env.ADB_EXECUTABLE?.trim();
    if (configured) {
      return configured;
    }

    const binaryName = process.platform === 'win32' ? 'adb.exe' : 'adb';

    // 2. Check downloaded platform-tools (~/.android-mcp-server/platform-tools/)
    const downloaded = getDownloadedAdbPath();
    if (downloaded) {
      return downloaded;
    }

    // 3. Check ANDROID_SDK_ROOT / ANDROID_HOME / platform-tools
    const sdkRoot = process.env.ANDROID_SDK_ROOT?.trim() || process.env.ANDROID_HOME?.trim();
    if (sdkRoot) {
      const sdkAdb = path.join(sdkRoot, 'platform-tools', binaryName);
      if (existsSync(sdkAdb)) {
        return sdkAdb;
      }
    }

    // 4. Fallback to PATH — return bare name (resolved to full path lazily
    //    by getAdbExecutablePath() to avoid blocking sync calls)
    return binaryName;
  }

  /**
   * Resolves the full filesystem path to the `adb` binary. Unlike
   * {@link getAdbExecutable} (which may return a bare name like `"adb"` when
   * only found on PATH), this method performs a `where`/`which` lookup to
   * return the absolute path. Falls back to the bare name if the lookup
   * fails.
   */
  async getAdbExecutablePath(): Promise<string> {
    const exe = this.getAdbExecutable();
    // Already an absolute/relative path (env var, SDK, or downloaded)
    if (exe !== 'adb' && exe !== 'adb.exe') {
      return exe;
    }
    // Bare name — resolve via where/which
    try {
      if (process.platform === 'win32') {
        // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
        const result = await execa('where', [exe], { reject: false });
        const first = String(result.stdout || '')
          .split('\n')
          .map((l) => l.trim())
          .filter(Boolean)[0];
        if (first) return first;
      } else {
        // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
        const result = await execa('which', [exe], { reject: false });
        const first = String(result.stdout || '')
          .trim()
          .split('\n')[0];
        if (first) return first;
      }
    } catch {
      /* where/which not available */
    }
    return exe;
  }

  /**
   * Replaces the daemon launcher (used by tests to inject a mock).
   * @param launcher - The new launcher implementation.
   */
  static setDaemonLauncher(launcher: AdbDaemonLauncher): void {
    AdbClient.daemonLauncher = launcher;
  }

  private async runAdbStartServerCommand(): Promise<boolean> {
    const executable = this.getAdbExecutable();

    const result = await AdbClient.daemonLauncher.startServer(executable, process.env);

    if (result.success) {
      return true;
    }

    const combinedOutput = String(result.output || '').trim();
    if (combinedOutput) {
      console.error(
        `[WARN][ADB] adb start-server returned code ${result.exitCode ?? 'unknown'}: ${combinedOutput}`,
      );
    }

    return false;
  }

  private async waitForServerAfterStart(maxAttempts = 8, intervalMs = 250): Promise<boolean> {
    for (let i = 0; i < maxAttempts; i += 1) {
      try {
        this.resetServerClient();
        // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
        await this.getServerClient().getVersion();
        return true;
      } catch {
        await new Promise((resolve) => setTimeout(resolve, intervalMs));
      }
    }

    return false;
  }

  private async ensureServerReachable(autoStartIfNeeded = true): Promise<boolean> {
    try {
      await this.getServerClient().getVersion();
      return true;
    } catch {
      if (!autoStartIfNeeded || !this.canAutoStartLocalServer()) {
        return false;
      }

      if (!AdbClient.serverStartInFlight) {
        AdbClient.serverStartInFlight = (async () => {
          const started = await this.runAdbStartServerCommand();
          if (!started) {
            return false;
          }

          return this.waitForServerAfterStart();
        })().finally(() => {
          AdbClient.serverStartInFlight = null;
        });
      }

      return AdbClient.serverStartInFlight;
    }
  }

  /**
   * Generate payload used by Android Wireless Debugging QR pairing
   */
  createWifiQrPairingPayload(): WifiQrPairingPayload {
    // mDNS service names used by ADB pairing are significantly more reliable
    // when limited to alphanumeric characters. Special characters may get
    // escaped by DNS-SD and break endpoint discovery/matching.
    const serviceAlphabet = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789';
    const passwordAlphabet = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789';

    const randomToken = this.randomFromAlphabet(10, serviceAlphabet);
    const password = this.randomFromAlphabet(12, passwordAlphabet);
    const serviceName = `studio-${randomToken}`;
    const qrPayload = `WIFI:T:ADB;S:${serviceName};P:${password};;`;

    return {
      serviceName,
      password,
      qrPayload,
    };
  }

  private randomFromAlphabet(length: number, alphabet: string): string {
    const bytes = randomBytes(length);
    let output = '';

    for (let i = 0; i < length; i++) {
      output += alphabet[bytes[i] % alphabet.length];
    }

    return output;
  }

  /**
   * Wait for a specific mdns pairing service name and return its endpoint
   */
  async discoverWifiPairingEndpointByServiceName(
    serviceName: string,
    timeoutMs = 120000,
    pollIntervalMs = 1000,
  ): Promise<string | null> {
    const startedAt = Date.now();
    const expectedServiceName = normalizeMdnsServiceName(serviceName);
    let attempt = 0;

    console.error(
      `[INFO][ADB][mdns-pairing] start discovery service='${serviceName}' normalized='${expectedServiceName}' timeoutMs=${timeoutMs} pollIntervalMs=${pollIntervalMs}`,
    );

    while (Date.now() - startedAt < timeoutMs) {
      attempt += 1;
      // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
      const services = await this.listMdnsServices();
      const pairingServices = services.filter(
        (service) => service.type === '_adb-tls-pairing._tcp',
      );
      const connectServices = services.filter(
        (service) => service.type === '_adb-tls-connect._tcp',
      );
      const matched = services.find((service) => {
        if (service.type !== '_adb-tls-pairing._tcp' || !service.endpoint) {
          return false;
        }

        const normalizedCurrent = normalizeMdnsServiceName(service.name);
        return normalizedCurrent === expectedServiceName;
      });

      const elapsedMs = Date.now() - startedAt;
      const pairingPreview = pairingServices
        .slice(0, 3)
        .map((service) => `${service.name} -> ${service.endpoint}`)
        .join(' | ');
      const connectPreview = connectServices
        .slice(0, 3)
        .map((service) => `${service.name} -> ${service.endpoint}`)
        .join(' | ');
      console.error(
        `[INFO][ADB][mdns-pairing] attempt=${attempt} elapsedMs=${elapsedMs} total=${services.length} pairing=${pairingServices.length} connect=${connectServices.length}` +
          ` pairingPreview=${pairingPreview || '<none>'} connectPreview=${connectPreview || '<none>'}`,
      );

      if (matched) {
        console.error(
          `[INFO][ADB][mdns-pairing] matched service='${matched.name}' endpoint='${matched.endpoint}' on attempt=${attempt}`,
        );
        return matched.endpoint;
      }

      await new Promise((resolve) => setTimeout(resolve, pollIntervalMs));
    }

    console.error(
      `[WARN][ADB][mdns-pairing] timeout service='${serviceName}' normalized='${expectedServiceName}' timeoutMs=${timeoutMs}`,
    );

    return null;
  }

  /**
   * Set the target device serial
   */
  setDevice(serial: string): void {
    this.deviceSerial = serial;
  }

  /**
   * Clear selected target device serial.
   */
  clearDevice(): void {
    this.deviceSerial = undefined;
  }

  /**
   * Get currently selected target device serial (if any).
   */
  getDeviceSerial(): string | undefined {
    return this.deviceSerial;
  }

  private getDeviceSelector(): DeviceSelector | undefined {
    return this.deviceSerial ? { serial: this.deviceSerial } : undefined;
  }

  /**
   * Creates a low-level `Adb` (yume-chan) transport for an arbitrary device
   * serial, independent of the currently "selected" device. Used by features
   * that need to target any connected device directly (e.g. Live Preview /
   * scrcpy sessions), rather than only the tool-call target device.
   *
   * @param serial - The ADB serial of the device to create a transport for.
   */
  async createAdbForSerial(serial: string): Promise<Adb> {
    const client = this.getServerClient();
    return client.createAdb({ serial });
  }

  private getSerialHost(serial: string): string | null {
    const separatorIndex = serial.lastIndexOf(':');
    if (separatorIndex <= 0) {
      return null;
    }

    return serial.slice(0, separatorIndex);
  }

  private async tryAutoHealDeviceSerial(reason: string): Promise<boolean> {
    const currentSerial = this.deviceSerial;
    if (!currentSerial) {
      return false;
    }

    try {
      const devices = await this.listDevices();
      const connected = devices.filter((d) => d.state === 'device');
      if (connected.length === 0) {
        return false;
      }

      const host = this.getSerialHost(currentSerial);
      let candidate = host
        ? connected.find((d) => d.serial !== currentSerial && d.serial.startsWith(`${host}:`))
        : undefined;

      // Only fall back to the single available device when the current serial is NOT a WiFi
      // address (i.e. USB devices whose serial changed after replug). For WiFi serials, a
      // mismatch in host means the user explicitly provided the wrong IP — do not silently
      // redirect to a completely different device.
      if (!candidate && !host && connected.length === 1 && connected[0].serial !== currentSerial) {
        candidate = connected[0];
      }

      if (!candidate) {
        return false;
      }

      this.deviceSerial = candidate.serial;
      console.error(
        `[INFO][ADB][auto-heal] Switched stale serial '${currentSerial}' -> '${candidate.serial}' (${reason})`,
      );
      return true;
    } catch (error: unknown) {
      console.error(
        `[WARN][ADB][auto-heal] Failed to heal serial: ${toErrorMessage(error, 'unknown error')}`,
      );
      return false;
    }
  }

  private async withAutoHealRetry<T>(reason: string, operation: () => Promise<T>): Promise<T> {
    try {
      return await operation();
    } catch (error: unknown) {
      const healed = await this.tryAutoHealDeviceSerial(reason);
      if (!healed) {
        throw error;
      }

      return operation();
    }
  }

  /**
   * Resolve target device for commands that require a single device context.
   */
  private async ensureTargetDevice(): Promise<AdbResult | null> {
    if (this.deviceSerial) {
      return null;
    }

    try {
      const devices = await this.listDevices();
      const connected = devices.filter((d) => d.state === 'device');

      if (connected.length === 1) {
        this.deviceSerial = connected[0].serial;
        return null;
      }

      if (connected.length === 0) {
        const known =
          devices.length > 0
            ? ` Detected (non-ready) devices: ${devices.map((d) => `${d.serial}(${d.state})`).join(', ')}`
            : '';
        return {
          success: false,
          error: `No connected Android device in state 'device'.${known}`,
        };
      }

      const firstSerial = connected[0]?.serial;
      const example = firstSerial ? ` Example: { "serial": "${firstSerial}" }` : '';

      return {
        success: false,
        error: `Multiple connected Android devices detected (${connected.map((d) => d.serial).join(', ')}). Provide 'serial' in tool input.${example}`,
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'Failed to resolve target Android device'),
      };
    }
  }

  private async createAdbForTarget(): Promise<Adb> {
    const client = this.getServerClient();
    const selector = this.getDeviceSelector();
    return client.createAdb(selector);
  }

  private async runShellCommand(
    adb: Adb,
    command: string,
  ): Promise<{ stdout: string; stderr: string; exitCode: number }> {
    const shellProtocol = adb.subprocess.shellProtocol;

    if (shellProtocol?.isSupported) {
      const result = await shellProtocol.spawnWaitText(command);
      return {
        stdout: result.stdout,
        stderr: result.stderr,
        exitCode: result.exitCode,
      };
    }

    const output = await adb.subprocess.noneProtocol.spawnWaitText(command);
    return {
      stdout: output,
      stderr: '',
      exitCode: 0,
    };
  }

  private async forwardRequest(command: string, requireDevice: boolean): Promise<AdbResult> {
    const client = this.getServerClient();

    let request: string;
    if (requireDevice) {
      const selector = this.getDeviceSelector();
      request = AdbServerClient.formatDeviceService(selector, command);
    } else {
      request = `host:${command}`;
    }

    const connection = await client.createConnection(request);
    try {
      const output = await tryReadServerString(connection);
      return {
        success: true,
        output: output || undefined,
      };
    } finally {
      await connection.dispose();
    }
  }

  /**
   * Check if ADB server is reachable.
   */
  async verifyAdb(): Promise<boolean> {
    return this.ensureServerReachable(true);
  }

  /**
   * Get ADB server version string
   */
  async getAdbVersion(): Promise<AdbResult> {
    try {
      const reachable = await this.ensureServerReachable(true);
      if (!reachable) {
        return {
          success: false,
          error:
            'ADB server not reachable (check ADB_SERVER_HOST / ADB_SERVER_PORT or start adb server)',
        };
      }

      const version = await this.getServerClient().getVersion();
      return {
        success: true,
        output: `ADB server protocol version: ${version.toString(16)}`,
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'Failed to read ADB server version'),
      };
    }
  }

  /**
   * Ensure ADB server is reachable.
   */
  async startServer(): Promise<AdbResult> {
    try {
      const reachable = await this.ensureServerReachable(true);
      if (reachable) {
        return {
          success: true,
          output: 'ADB server is reachable',
        };
      }

      return {
        success: false,
        error: 'ADB server is not reachable on configured host/port',
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'ADB server is not reachable on configured host/port'),
      };
    }
  }

  /**
   * Clear stale transports/tunnels while keeping daemon reachable.
   */
  async cleanupStaleConnections(): Promise<AdbResult> {
    const steps: string[] = [];
    const warnings: string[] = [];

    this.clearDevice();

    try {
      const devices = await this.listDevices();
      for (const device of devices) {
        if (device.serial.includes(':')) {
          try {
            // biome-ignore lint/performance/noAwaitInLoops: sequential cleanup of stale connections
            await this.getServerClient().wireless.disconnect(device.serial);
            steps.push(`disconnect:${device.serial}`);
          } catch (error: unknown) {
            warnings.push(`disconnect:${device.serial}: ${toErrorMessage(error, 'unknown error')}`);
          }
        }
      }
    } catch (error: unknown) {
      warnings.push(`disconnect-scan: ${toErrorMessage(error, 'unknown error')}`);
    }

    try {
      await this.getServerClient().reconnectDevice('offline');
      steps.push('reconnect-offline');
    } catch (error: unknown) {
      warnings.push(`reconnect-offline: ${toErrorMessage(error, 'unknown error')}`);
    }

    try {
      const connected = (await this.listDevices()).filter((device) => device.state === 'device');
      for (const device of connected) {
        try {
          this.setDevice(device.serial);
          // biome-ignore lint/performance/noAwaitInLoops: sequential dependency on device state
          const adb = await this.createAdbForTarget();
          try {
            await adb.reverse.removeAll();
            steps.push(`reverse-remove-all:${device.serial}`);
          } finally {
            await adb.close();
          }
        } catch (error: unknown) {
          warnings.push(
            `reverse-remove-all:${device.serial}: ${toErrorMessage(error, 'unknown error')}`,
          );
        }
      }
    } catch (error: unknown) {
      warnings.push(`reverse-scan: ${toErrorMessage(error, 'unknown error')}`);
    }

    try {
      await this.getServerClient().connector.clearReverseTunnels();
      steps.push('clear-reverse-tunnels');
    } catch (error: unknown) {
      warnings.push(`clear-reverse-tunnels: ${toErrorMessage(error, 'unknown error')}`);
    }

    return {
      success: true,
      output: `Cleanup completed: ${steps.join(', ') || 'no-op'}`,
      error: warnings.length > 0 ? warnings.join(' | ') : undefined,
    };
  }

  /**
   * Switch transport to USB mode
   */
  async forceUsbMode(): Promise<AdbResult> {
    try {
      const target = await this.ensureTargetDevice();
      if (target) return target;

      const output = await this.withAutoHealRetry('forceUsbMode', async () => {
        const adb = await this.createAdbForTarget();
        try {
          return await adb.tcpip.disable();
        } finally {
          await adb.close();
        }
      });

      return {
        success: true,
        output: output.trim() || 'USB mode enabled',
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'Failed to switch adb transport to USB mode'),
      };
    }
  }

  /**
   * Wait until at least one device becomes available to ADB
   */
  async waitForDevice(timeoutMs = 30000): Promise<AdbResult> {
    const startedAt = Date.now();

    while (Date.now() - startedAt < timeoutMs) {
      try {
        // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
        const devices = await this.listDevices();
        const connected = devices.find((device) => device.state === 'device');
        if (connected) {
          return {
            success: true,
            output: `Device detected: ${connected.serial}`,
          };
        }
      } catch {
        // Continue polling until timeout.
      }

      await new Promise((resolve) => setTimeout(resolve, 500));
    }

    return {
      success: false,
      error: `Timed out waiting for USB device after ${timeoutMs}ms`,
    };
  }

  /**
   * Connect to a device via ADB WiFi using the CLI (`adb connect`).
   * Used as a fallback when the yume-chan library throws a parse error (e.g.
   * "Invalid hex char 23" for the `#` character that appears in some ADB
   * protocol responses).
   */
  private async connectWifiViaCli(address: string, timeoutMs: number): Promise<AdbResult> {
    const adbExecutable = this.getAdbExecutable();
    console.error(`[INFO][ADB][wifi-connect][cli] attempting adb connect ${address}`);

    try {
      // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
      const result = await execa(adbExecutable, ['connect', address], {
        reject: false,
        all: true,
        timeout: timeoutMs,
        env: { ...process.env },
      });

      const output = String(result.all || result.stderr || result.stdout || '').trim();
      const success = result.exitCode === 0 || CONNECTED_TO_RE.test(output);

      if (success) {
        this.setDevice(address);
        console.error(
          `[INFO][ADB][wifi-connect][cli] success ${address}: ${output || '<no output>'}`,
        );
        return { success: true, output: output || `connected to ${address}` };
      }

      console.error(
        `[WARN][ADB][wifi-connect][cli] failed ${address}: ${output || `exitCode=${result.exitCode}`}`,
      );
      return { success: false, error: output || `adb connect failed (exit ${result.exitCode})` };
    } catch (error: unknown) {
      const message = toErrorMessage(error, 'adb connect execution failed');
      console.error(`[WARN][ADB][wifi-connect][cli] execution error ${address}: ${message}`);
      return { success: false, error: message };
    }
  }

  /**
   * Connect to a device via ADB WiFi.
   * Tries the yume-chan library first (preferred, gives structured errors).
   * Falls back to `adb connect` CLI when the library throws a parse error so
   * that transient protocol oddities don't block auto-reconnect.
   */
  async connectWifi(ipAddress: string, timeoutMs = 5000): Promise<AdbResult> {
    const normalizedAddress = normalizeAddress(ipAddress);
    console.error(`[INFO][ADB][wifi-connect] attempting connect to ${normalizedAddress}`);

    let libraryError: string | undefined;

    try {
      const timeoutPromise = new Promise<never>((_, reject) =>
        setTimeout(() => reject(new Error(`Connection timed out after ${timeoutMs}ms`)), timeoutMs),
      );
      await Promise.race([
        this.getServerClient().wireless.connect(normalizedAddress),
        timeoutPromise,
      ]);
      this.setDevice(normalizedAddress);
      console.error(`[INFO][ADB][wifi-connect] success ${normalizedAddress}`);
      return { success: true, output: `connected to ${normalizedAddress}` };
    } catch (error: unknown) {
      const message = toErrorMessage(error, 'WiFi connection failed');
      const isAlreadyConnected = message.toLowerCase().includes('already connected');

      if (isAlreadyConnected) {
        this.setDevice(normalizedAddress);
        console.error(`[INFO][ADB][wifi-connect] already connected ${normalizedAddress}`);
        return { success: true, output: message };
      }

      libraryError = message;
      console.error(
        `[WARN][ADB][wifi-connect] library failed ${normalizedAddress}: ${message}, trying CLI fallback`,
      );
    }

    // CLI fallback handles parse errors like "Invalid hex char 23" thrown by
    // the yume-chan library for certain ADB protocol responses.
    const cliResult = await this.connectWifiViaCli(normalizedAddress, timeoutMs);
    if (cliResult.success) return cliResult;

    return {
      success: false,
      error: `${libraryError} | CLI: ${cliResult.error ?? 'unknown'}`,
    };
  }

  /**
   * Pair with a device via ADB Wireless Debugging pairing code
   */
  private async pairWifiViaCli(address: string, pairingCode: string): Promise<AdbResult> {
    const adbExecutable = this.getAdbExecutable();

    console.error(
      `[INFO][ADB][wifi-pair][cli] attempting adb pair ${address} (codeLength=${pairingCode?.length || 0})`,
    );

    try {
      // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
      const result = await execa(adbExecutable, ['pair', address, pairingCode], {
        reject: false,
        all: true,
        timeout: 20000,
        env: { ...process.env },
      });

      const output = String(result.all || result.stderr || result.stdout || '').trim();
      const successByExit = result.exitCode === 0;
      const successByText = PAIRED_SUCCESS_RE.test(output);
      const success = successByExit || successByText;

      if (success) {
        console.error(`[INFO][ADB][wifi-pair][cli] success ${address}: ${output || '<no output>'}`);
        return {
          success: true,
          output: output || `Successfully paired to ${address}`,
        };
      }

      console.error(
        `[WARN][ADB][wifi-pair][cli] failed ${address}: ${output || `exitCode=${result.exitCode}`}`,
      );
      return {
        success: false,
        error: output || `adb pair failed with exit code ${result.exitCode}`,
      };
    } catch (error: unknown) {
      const message = toErrorMessage(error, 'adb pair execution failed');
      console.error(`[WARN][ADB][wifi-pair][cli] execution error ${address}: ${message}`);
      return {
        success: false,
        error: message,
      };
    }
  }

  private async restartAdbServerForPairingRecovery(): Promise<void> {
    const adbExecutable = this.getAdbExecutable();
    console.error('[INFO][ADB][wifi-pair][recovery] restarting adb server before retry...');

    // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
    const killResult = await execa(adbExecutable, ['kill-server'], {
      reject: false,
      all: true,
      timeout: 10000,
      env: { ...process.env },
    });

    const killOutput = String(
      killResult.all || killResult.stderr || killResult.stdout || '',
    ).trim();
    if (killOutput) {
      console.error(`[INFO][ADB][wifi-pair][recovery] kill-server output: ${killOutput}`);
    }

    const startOk = await this.runAdbStartServerCommand();
    if (!startOk) {
      throw new Error('ADB recovery failed: could not start adb server after kill-server');
    }

    const reachable = await this.waitForServerAfterStart(10, 250);
    if (!reachable) {
      throw new Error('ADB recovery failed: adb server not reachable after restart');
    }

    this.resetServerClient();
    console.error('[INFO][ADB][wifi-pair][recovery] adb server restart completed.');
  }

  /**
   * Pair with a device via ADB Wireless Debugging pairing code.
   * Falls back to CLI, and retries after restarting the ADB server on
   * recoverable errors.
   * @param ipAddress - Pairing endpoint address (`host:port`).
   * @param pairingCode - The 6-digit pairing code.
   * @returns Result indicating success or failure.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: pairing flow with CLI fallback and server restart recovery
  async pairWifi(ipAddress: string, pairingCode: string): Promise<AdbResult> {
    const normalizedAddress = normalizeAddress(ipAddress);
    console.error(
      `[INFO][ADB][wifi-pair] attempting pair to ${normalizedAddress}, codeLength=${pairingCode?.length || 0}`,
    );

    try {
      await this.getServerClient().wireless.pair(normalizedAddress, pairingCode);
      console.error(`[INFO][ADB][wifi-pair] success ${normalizedAddress}`);

      return {
        success: true,
        output: `Successfully paired to ${normalizedAddress}`,
      };
    } catch (error: unknown) {
      const apiError = toErrorMessage(error, 'Pairing failed');
      console.error(`[WARN][ADB][wifi-pair] failed ${normalizedAddress}: ${apiError}`);

      const cliFallback = await this.pairWifiViaCli(normalizedAddress, pairingCode);
      if (cliFallback.success) {
        return {
          success: true,
          output: cliFallback.output || `Successfully paired to ${normalizedAddress}`,
        };
      }

      const combinedFirstError = `${apiError} | ${cliFallback.error || ''}`;
      if (isRecoverablePairingError(combinedFirstError)) {
        console.error(
          '[WARN][ADB][wifi-pair] recoverable pairing error detected, trying adb recovery + retry...',
        );
        try {
          await this.restartAdbServerForPairingRecovery();
          const cliRetry = await this.pairWifiViaCli(normalizedAddress, pairingCode);
          if (cliRetry.success) {
            return {
              success: true,
              output: cliRetry.output || `Successfully paired to ${normalizedAddress}`,
            };
          }

          return {
            success: false,
            error: `Pairing failed (API): ${apiError}${cliFallback.error ? ` | Pairing failed (CLI #1): ${cliFallback.error}` : ''}${cliRetry.error ? ` | Pairing failed (CLI #2 after recovery): ${cliRetry.error}` : ''}`,
          };
        } catch (recoveryError: unknown) {
          const recoveryMessage = toErrorMessage(recoveryError, 'ADB recovery retry failed');
          return {
            success: false,
            error: `Pairing failed (API): ${apiError}${cliFallback.error ? ` | Pairing failed (CLI #1): ${cliFallback.error}` : ''} | Recovery error: ${recoveryMessage}`,
          };
        }
      }

      return {
        success: false,
        error: `Pairing failed (API): ${apiError}${cliFallback.error ? ` | Pairing failed (CLI): ${cliFallback.error}` : ''}`,
      };
    }
  }

  /**
   * List mDNS-advertised ADB services
   */
  async listMdnsServices(): Promise<MdnsService[]> {
    const reachable = await this.ensureServerReachable(true);
    if (!reachable) {
      console.error('[WARN][ADB][mdns] ADB server not reachable, cannot list mDNS services');
      return [];
    }

    try {
      const services = await this.getServerClient().mDns.getServices();
      const mapped = services.map((service) => ({
        name: service.name,
        type: service.service,
        endpoint: service.address,
      }));

      if (mapped.length > 0) {
        return mapped;
      }

      // Fallback: some adb/server setups return empty via API while CLI still reports services.
      // This avoids endless "mDNS poll #N total=0" loops in QR pairing wizard.
      try {
        // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
        const cli = await execa(this.getAdbExecutable(), ['mdns', 'services'], {
          timeout: 5000,
          reject: false,
          env: process.env,
        });
        const parsed = parseMdnsServicesFromCliOutput(`${cli.stdout || ''}\n${cli.stderr || ''}`);
        if (parsed.length > 0) {
          console.error(`[INFO][ADB][mdns] fallback CLI returned ${parsed.length} service(s)`);
          return parsed;
        }
      } catch (fallbackError: unknown) {
        console.error(
          `[WARN][ADB][mdns] fallback CLI failed: ${toErrorMessage(fallbackError, 'unknown error')}`,
        );
      }

      return mapped;
    } catch (error: unknown) {
      console.error(
        `[WARN][ADB][mdns] mDns.getServices() failed: ${toErrorMessage(error, 'unknown error')}`,
      );

      try {
        // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
        const cli = await execa(this.getAdbExecutable(), ['mdns', 'services'], {
          timeout: 5000,
          reject: false,
          env: process.env,
        });
        const parsed = parseMdnsServicesFromCliOutput(`${cli.stdout || ''}\n${cli.stderr || ''}`);
        if (parsed.length > 0) {
          console.error(
            `[INFO][ADB][mdns] fallback CLI returned ${parsed.length} service(s) after API failure`,
          );
          return parsed;
        }
      } catch (fallbackError: unknown) {
        console.error(
          `[WARN][ADB][mdns] fallback CLI after API failure failed: ${toErrorMessage(fallbackError, 'unknown error')}`,
        );
      }

      return [];
    }
  }

  /**
   * Discover an `_adb-tls-connect` mDNS endpoint, optionally filtered by host.
   * @param host - Optional host to match against the endpoint.
   * @returns The matching endpoint string, or `null` if none found.
   */
  async discoverWifiConnectEndpoint(host?: string): Promise<string | null> {
    const services = await this.listMdnsServices();
    const connectServices = services.filter((s) => s.type === '_adb-tls-connect._tcp');

    if (host) {
      const matched = connectServices.find((s) => s.endpoint.startsWith(`${host}:`));
      return matched?.endpoint || null;
    }

    return connectServices.length > 0 ? connectServices[0].endpoint : null;
  }

  /**
   * Disconnect from a WiFi device. If no address is given, disconnects all
   * WiFi (TCP) devices known to the ADB server.
   * @param ipAddress - Optional target address or mDNS serial to disconnect.
   * @returns Result indicating success or failure.
   */
  async disconnectWifi(ipAddress?: string): Promise<AdbResult> {
    try {
      const target = ipAddress
        ? normalizeWifiDisconnectTarget(ipAddress)
        : this.deviceSerial
          ? normalizeWifiDisconnectTarget(this.deviceSerial)
          : undefined;

      if (target) {
        await this.getServerClient().wireless.disconnect(target);
      } else {
        const devices = await this.listDevices();
        const wifiDevices = devices.filter((device) => device.serial.includes(':'));

        for (const wifiDevice of wifiDevices) {
          try {
            // biome-ignore lint/performance/noAwaitInLoops: sequential cleanup of wifi connections
            await this.getServerClient().wireless.disconnect(wifiDevice.serial);
          } catch {
            // Best effort for disconnect-all mode.
          }
        }
      }

      if (!ipAddress && this.deviceSerial) {
        this.deviceSerial = undefined;
      } else if (target && this.deviceSerial) {
        const normalizedCurrentSerial = normalizeWifiDisconnectTarget(this.deviceSerial);
        if (normalizedCurrentSerial === target || this.deviceSerial === target) {
          this.deviceSerial = undefined;
        }
      }

      return {
        success: true,
        output: target ? `disconnected ${target}` : 'disconnected',
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'Disconnect failed'),
      };
    }
  }

  /**
   * List connected Android devices
   */
  async listDevices(): Promise<AdbDevice[]> {
    const devices = await this.getServerClient().getDevices(['device', 'offline', 'unauthorized']);

    return devices.map((device) => ({
      serial: device.serial,
      state: device.state,
      product: device.product,
      model: device.model,
      device: device.device,
    }));
  }

  /**
   * Get the first connected device
   */
  async getConnectedDevice(): Promise<AdbDevice | null> {
    const devices = await this.listDevices();
    const connected = devices.filter((d) => d.state === 'device');
    return connected.length > 0 ? connected[0] : null;
  }

  /**
   * Execute a shell command on the device
   */
  async shell(command: string): Promise<AdbResult> {
    try {
      const target = await this.ensureTargetDevice();
      if (target) return target;

      if (!command?.trim()) {
        return {
          success: false,
          error: 'Shell command is required',
        };
      }

      const result = await this.withAutoHealRetry('shell', async () => {
        const adb = await this.createAdbForTarget();
        try {
          return await this.runShellCommand(adb, command);
        } finally {
          await adb.close();
        }
      });

      return {
        success: result.exitCode === 0,
        output: result.stdout.trim(),
        error:
          result.stderr.trim() ||
          (result.exitCode !== 0 ? `Shell exited with code ${result.exitCode}` : undefined),
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'Unknown error'),
      };
    }
  }

  /**
   * Execute a host-side adb command (forward, reverse, kill-server, emu, etc.)
   * through the ADB server protocol rather than spawning the `adb` CLI.
   * @param args - Command arguments (e.g. `['forward', 'tcp:9222', 'localabstract:...']`).
   * @param options - Optional `requireDevice` flag and timeout/buffer hints.
   * @returns Result indicating success or failure.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: dispatches multiple host-side ADB commands with per-command error handling
  async hostAdb(
    args: string[],
    options?: { requireDevice?: boolean; timeoutMs?: number; maxBuffer?: number },
  ): Promise<AdbResult> {
    void options?.timeoutMs;
    void options?.maxBuffer;

    try {
      const requireDevice = options?.requireDevice ?? false;
      if (requireDevice) {
        const target = await this.ensureTargetDevice();
        if (target) return target;
      }

      if (args.length === 0) {
        return {
          success: false,
          error: 'ADB command args are required',
        };
      }

      const [command, ...rest] = args;

      if (command === 'kill-server') {
        await this.getServerClient().killServer();
        this.resetServerClient();
        this.clearDevice();
        return {
          success: true,
          output: 'ADB server stopped',
        };
      }

      if (command === 'disconnect') {
        const target = rest[0];
        return this.disconnectWifi(target);
      }

      if (command === 'reconnect' && rest[0] === 'offline') {
        await this.getServerClient().reconnectDevice('offline');
        return {
          success: true,
          output: 'reconnected offline devices',
        };
      }

      if (command === 'forward') {
        if (rest[0] === '--remove-all') {
          return this.forwardRequest('killforward-all', requireDevice);
        }

        if (rest[0] === '--remove' && rest[1]) {
          return this.forwardRequest(`killforward:${rest[1]}`, requireDevice);
        }

        if (rest.length >= 2) {
          return this.forwardRequest(`forward:${rest[0]};${rest[1]}`, requireDevice);
        }

        return {
          success: false,
          error: 'Unsupported forward arguments',
        };
      }

      if (command === 'reverse') {
        if (rest[0] === '--remove-all') {
          if (!requireDevice) {
            const devices = (await this.listDevices()).filter(
              (device) => device.state === 'device',
            );
            for (const device of devices) {
              this.setDevice(device.serial);
              // biome-ignore lint/performance/noAwaitInLoops: sequential dependency on device state
              const adb = await this.createAdbForTarget();
              try {
                await adb.reverse.removeAll();
              } finally {
                await adb.close();
              }
            }
          } else {
            const adb = await this.createAdbForTarget();
            try {
              await adb.reverse.removeAll();
            } finally {
              await adb.close();
            }
          }

          return {
            success: true,
            output: 'reverse tunnels removed',
          };
        }

        return {
          success: false,
          error: 'Unsupported reverse arguments',
        };
      }

      if (command === 'emu') {
        const payload = rest.join(' ').trim();
        if (!payload) {
          return {
            success: false,
            error: 'Emulator command payload is required',
          };
        }

        const response = await this.forwardRequest(`emu:${payload}`, true);
        return {
          success: response.success,
          output: response.output,
          error: response.error,
        };
      }

      return {
        success: false,
        error: `Unsupported host ADB command: ${command}`,
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'ADB command failed'),
      };
    }
  }

  /**
   * Installs an APK on the device by pushing it via `adb sync` and running `pm install`.
   * @param apkPath - Local filesystem path to the `.apk` file.
   * @param options - Optional flags: `reinstall` (`-r`), `grantPermissions` (`-g`), and `onProgress` callback.
   * @returns Result indicating success or failure.
   */
  async install(
    apkPath: string,
    options?: {
      reinstall?: boolean;
      grantPermissions?: boolean;
      onProgress?: (transferred: number, total: number) => void;
    },
  ): Promise<AdbResult> {
    try {
      const target = await this.ensureTargetDevice();
      if (target) return target;

      const validationError = await this.validateApkPath(apkPath);
      if (validationError) {
        return validationError;
      }

      const remotePath = `/data/local/tmp/mcp_install_${Date.now()}_${randomBytes(4).toString('hex')}.apk`;

      const result = await this.withAutoHealRetry('install', async () => {
        const adb = await this.createAdbForTarget();
        try {
          const fileBuffer = await fsPromises.readFile(apkPath);
          const sync = await adb.sync();

          try {
            await sync.write({
              filename: remotePath,
              file: bufferToChunkedReadableStream(fileBuffer, options?.onProgress),
              permission: 0o644,
            });
          } finally {
            await sync.dispose();
          }

          const installFlags = [
            'pm',
            'install',
            ...(options?.reinstall ? ['-r'] : []),
            ...(options?.grantPermissions ? ['-g'] : []),
            remotePath,
          ];

          const commandResult = await this.runShellCommand(adb, installFlags.join(' '));
          await adb.rm(remotePath, { force: true });

          return commandResult;
        } finally {
          await adb.close();
        }
      });

      const combined = `${result.stdout}\n${result.stderr}`;
      const success = INSTALL_SUCCESS_RE.test(combined);

      return {
        success,
        output: result.stdout.trim(),
        error: success
          ? result.stderr.trim() || undefined
          : result.stderr.trim() || result.stdout.trim() || 'Install failed',
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'Install failed'),
      };
    }
  }

  /**
   * Uninstall an application
   */
  async uninstall(packageName: string, keepData?: boolean): Promise<AdbResult> {
    try {
      const target = await this.ensureTargetDevice();
      if (target) return target;

      const result = await this.withAutoHealRetry('uninstall', async () => {
        const adb = await this.createAdbForTarget();
        try {
          return await this.runShellCommand(
            adb,
            ['pm', 'uninstall', ...(keepData ? ['-k'] : []), packageName].join(' '),
          );
        } finally {
          await adb.close();
        }
      });

      const combined = `${result.stdout}\n${result.stderr}`;
      const success = INSTALL_SUCCESS_RE.test(combined);

      return {
        success,
        output: result.stdout.trim(),
        error: success
          ? result.stderr.trim() || undefined
          : result.stderr.trim() || result.stdout.trim() || 'Uninstall failed',
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'Uninstall failed'),
      };
    }
  }

  /**
   * Push a file to the device
   */
  async push(
    localPath: string,
    remotePath: string,
    onProgress?: (transferred: number, total: number) => void,
  ): Promise<AdbResult> {
    try {
      const target = await this.ensureTargetDevice();
      if (target) return target;

      const result = await this.withAutoHealRetry('push', async () => {
        const adb = await this.createAdbForTarget();
        try {
          const content = await fsPromises.readFile(localPath);
          const sync = await adb.sync();

          try {
            await sync.write({
              filename: remotePath,
              file: bufferToChunkedReadableStream(content, onProgress),
              permission: 0o644,
            });
          } finally {
            await sync.dispose();
          }

          return true;
        } finally {
          await adb.close();
        }
      });

      if (!result) {
        return {
          success: false,
          error: 'Push failed',
        };
      }

      return {
        success: true,
        output: `Pushed ${localPath} -> ${remotePath}`,
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'Push failed'),
      };
    }
  }

  /**
   * Pull a file from the device
   */
  async pull(remotePath: string, localPath: string): Promise<AdbResult> {
    try {
      const target = await this.ensureTargetDevice();
      if (target) return target;

      await this.withAutoHealRetry('pull', async () => {
        const adb = await this.createAdbForTarget();
        try {
          const sync = await adb.sync();
          try {
            const stream = sync.read(remotePath);
            const content = await readStreamToBuffer(stream);
            await fsPromises.mkdir(path.dirname(localPath), { recursive: true });
            await fsPromises.writeFile(localPath, content);
          } finally {
            await sync.dispose();
          }
        } finally {
          await adb.close();
        }
      });

      return {
        success: true,
        output: `Pulled ${remotePath} -> ${localPath}`,
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'Pull failed'),
      };
    }
  }

  /**
   * Take a screenshot and save to local path
   */
  async screenshot(localPath?: string): Promise<AdbResult & { path?: string }> {
    try {
      const remotePath = `/sdcard/mcp_screenshot_${Date.now()}_${randomBytes(4).toString('hex')}.png`;
      const finalLocalPath = localPath || path.join(os.tmpdir(), `screenshot_${Date.now()}.png`);

      const captureResult = await this.shell(`screencap -p ${remotePath}`);
      if (!captureResult.success) {
        return {
          success: false,
          error: captureResult.error || 'Screenshot capture failed',
        };
      }

      const pullResult = await this.pull(remotePath, finalLocalPath);
      if (!pullResult.success) {
        return { ...pullResult, success: false };
      }

      await this.shell(`rm -f ${remotePath}`);

      return {
        success: true,
        output: `Screenshot saved to ${finalLocalPath}`,
        path: finalLocalPath,
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'Screenshot failed'),
      };
    }
  }

  private async validateApkPath(apkPath: string): Promise<AdbResult | null> {
    try {
      const stats = await fsPromises.stat(apkPath);
      if (!stats.isFile()) {
        return {
          success: false,
          error: `APK path is not a file: ${apkPath}`,
        };
      }

      if (stats.size <= 0) {
        return {
          success: false,
          error: `APK file is empty: ${apkPath}`,
        };
      }

      const file = await fsPromises.open(apkPath, 'r');
      try {
        const header = Buffer.alloc(4);
        await file.read(header, 0, 4, 0);
        const isZipLike = header[0] === 0x50 && header[1] === 0x4b; // PK..
        if (!isZipLike) {
          return {
            success: false,
            error: `File does not look like a valid APK/ZIP archive: ${apkPath}`,
          };
        }
      } finally {
        await file.close();
      }

      return null;
    } catch (error: unknown) {
      const err = error as { message?: string; code?: string };
      return {
        success: false,
        error:
          err.code === 'ENOENT'
            ? `APK file not found: ${apkPath}`
            : err.message || `Unable to access APK file: ${apkPath}`,
      };
    }
  }

  /**
   * Get logcat output
   */
  async logcat(options?: { lines?: number; filter?: string; clear?: boolean }): Promise<AdbResult> {
    try {
      const target = await this.ensureTargetDevice();
      if (target) return target;

      if (options?.clear) {
        const clearResult = await this.shell('logcat -c');
        if (!clearResult.success) {
          return clearResult;
        }
        return {
          success: true,
          output: 'Logcat cleared',
        };
      }

      const lineLimit = options?.lines || 100;
      const filterPart = options?.filter ? ` ${options.filter}` : '';
      const result = await this.shell(`logcat -d -t ${lineLimit}${filterPart}`);

      return {
        success: result.success,
        output: result.output,
        error: result.error,
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'Logcat failed'),
      };
    }
  }

  /**
   * Perform tap at coordinates
   */
  async tap(x: number, y: number): Promise<AdbResult> {
    return this.shell(`input tap ${Math.round(x)} ${Math.round(y)}`);
  }

  /**
   * Perform swipe gesture
   */
  async swipe(
    fromX: number,
    fromY: number,
    toX: number,
    toY: number,
    durationMs?: number,
  ): Promise<AdbResult> {
    const duration = durationMs || 300;
    return this.shell(
      `input swipe ${Math.round(fromX)} ${Math.round(fromY)} ${Math.round(toX)} ${Math.round(toY)} ${duration}`,
    );
  }

  /**
   * Input text (must have focus on input field)
   */
  async inputText(text: string): Promise<AdbResult> {
    const escapedText = text
      .replace(/\\/g, '\\\\')
      .replace(/"/g, '\\"')
      .replace(/\$/g, '\\$')
      .replace(/`/g, '\\`')
      .replace(/ /g, '%s');

    return this.shell(`input text "${escapedText}"`);
  }

  /**
   * Press a key event
   */
  async keyEvent(keyCode: number | string): Promise<AdbResult> {
    return this.shell(`input keyevent ${keyCode}`);
  }

  /**
   * Launch an app using monkey
   */
  async launchApp(packageName: string): Promise<AdbResult> {
    return this.shell(`monkey -p ${packageName} -c android.intent.category.LAUNCHER 1`);
  }

  /**
   * Get device screen resolution
   */
  async getScreenSize(): Promise<{ width: number; height: number } | null> {
    const result = await this.shell('wm size');
    if (!result.success || !result.output) return null;

    const match = result.output.match(PHYSICAL_SIZE_RE);
    if (!match) return null;

    return {
      width: parseInt(match[1], 10),
      height: parseInt(match[2], 10),
    };
  }

  /**
   * Returns the logical screen size - uses Override size when set (display overscan/density
   * override), otherwise falls back to Physical size. This is the coordinate space used by
   * `input tap` and UI automation events.
   */
  async getLogicalScreenSize(): Promise<{
    width: number;
    height: number;
    isOverride: boolean;
  } | null> {
    const result = await this.shell('wm size');
    if (!result.success || !result.output) return null;

    const overrideMatch = result.output.match(OVERRIDE_SIZE_RE);
    if (overrideMatch) {
      return {
        width: parseInt(overrideMatch[1], 10),
        height: parseInt(overrideMatch[2], 10),
        isOverride: true,
      };
    }

    const physMatch = result.output.match(PHYSICAL_SIZE_RE);
    if (!physMatch) return null;
    return {
      width: parseInt(physMatch[1], 10),
      height: parseInt(physMatch[2], 10),
      isOverride: false,
    };
  }

  /**
   * Dump UI hierarchy to file
   */
  async dumpUiHierarchy(localPath?: string): Promise<AdbResult & { path?: string }> {
    try {
      const remotePath = '/sdcard/window_dump.xml';
      const finalLocalPath = localPath || path.join(os.tmpdir(), `ui_dump_${Date.now()}.xml`);

      const dumpResult = await this.shell('uiautomator dump');
      if (!dumpResult.success && !dumpResult.output?.includes('UI hierarchy dumped')) {
        return { success: false, error: dumpResult.error || 'UI dump failed' };
      }

      const pullResult = await this.pull(remotePath, finalLocalPath);
      if (!pullResult.success) {
        return { success: false, error: pullResult.error || 'Failed to pull UI dump' };
      }

      await this.shell(`rm ${remotePath}`);

      return {
        success: true,
        output: `UI hierarchy saved to ${finalLocalPath}`,
        path: finalLocalPath,
      };
    } catch (error: unknown) {
      return {
        success: false,
        error: toErrorMessage(error, 'UI dump failed'),
      };
    }
  }
}

// Singleton instance
let adbClientInstance: AdbClient | null = null;

/**
 * Returns the singleton AdbClient instance, optionally pinning it to a specific device serial.
 * @param deviceSerial - Optional serial to pin the client to.
 * @returns The shared AdbClient instance.
 */
export function getAdbClient(deviceSerial?: string): AdbClient {
  if (!adbClientInstance) {
    adbClientInstance = new AdbClient(deviceSerial);
  } else if (deviceSerial) {
    adbClientInstance.setDevice(deviceSerial);
  }
  return adbClientInstance;
}
