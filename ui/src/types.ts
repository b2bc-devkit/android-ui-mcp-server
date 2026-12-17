/**
 * Shared type definitions for the admin UI.
 *
 * All types used across components, hooks, and utilities live here so that
 * any module can import them without creating circular dependencies.
 */

// ─── Setup phases ──────────────────────────────────────────────────────────

/** Ordered list of all possible setup wizard phases. */
export const SETUP_PHASES = [
  'init',
  'waiting-choice',
  'waiting-pairing-method',
  'discovering-pairing-endpoint',
  'pairing',
  'discovering-connect-endpoint',
  'waiting-connect-endpoint',
  'waiting-manual-fallback',
  'completed',
  'finished',
  'timeout',
  'error',
] as const;

/** A single setup phase value. */
export type SetupPhase = (typeof SETUP_PHASES)[number];

// ─── Status / transport / theme ────────────────────────────────────────────

/** Log severity level used in the diagnostics console. */
export type SetupStatusLevel = 'info' | 'warn' | 'error';

/** Transport choice in the wizard: USB cable or WiFi. */
export type TransportChoice = 'usb' | 'wifi' | null;

/** Pairing method choice: QR code, manual IP/PORT/CODE entry, or skip
 * pairing entirely for an already-paired device. */
export type PairingMethodChoice = 'qr' | 'manual' | 'skip' | null;

/** UI theme mode. */
export type ThemeMode = 'light' | 'dark';

/** Native UI event channel connection state. */
export type ChannelState = 'connecting' | 'connected' | 'error' | 'inactive';


// ─── Application updates ────────────────────────────────────────────────────

/** Update lifecycle phase reported by the native updater. */
export type AppUpdatePhase =
  | 'unsupported'
  | 'unchecked'
  | 'checking'
  | 'upToDate'
  | 'installing'
  | 'readyToRestart'
  | 'error';

/** User-facing application update status. */
export interface AppUpdateStatus {
  phase: AppUpdatePhase;
  currentVersion: string;
  availableVersion?: string;
  packageManager?: string;
  message?: string;
  checkedAtMs?: number;
}

// ─── Wireless pairing orchestrator progress ───────────────────────────────

/** Backend stage of one wireless pairing/connection attempt. */
export type PairingStage =
  | 'idle'
  | 'discovering-pairing'
  | 'pairing'
  | 'paired'
  | 'resolving-connect'
  | 'connecting'
  | 'verifying-online'
  | 'finished'
  | 'failed';

/** Typed wizard failure classification supplied by the backend. */
export type WizardFailureKind =
  | 'wrong-pairing-code-or-dropped'
  | 'pairing-endpoint-unreachable'
  | 'adb-server-fault'
  | 'pairing-discovery-timeout'
  | 'connect-discovery-timeout'
  | 'connect-failed'
  | 'connect-verification-failed'
  | 'unknown';

/** Structured state of the wireless pairing/connection orchestrator. */
export interface WizardProgress {
  /** Monotonic backend attempt identifier. */
  attempt: number;
  stage: PairingStage;
  method?: 'qr' | 'manual' | 'skip';
  /** Pairing endpoint (`ip:port`) involved in the pair step. */
  pairingEndpoint?: string;
  /** Final connect endpoint (`ip:port`) resolved or submitted. */
  connectEndpoint?: string;
  /** Device guid parsed from the successful pair reply. */
  guid?: string;
  failureKind?: WizardFailureKind;
  /** Raw backend detail — diagnostics fallback only, not the primary UI text. */
  failureDetail?: string;
  /** Whether repeating the failed user action is meaningful. */
  retryable: boolean;
  /** Unix timestamp (milliseconds) of the backend transition. */
  updatedAtMs: number;
  /** Monotonic backend transition sequence (never ties within one app run). */
  sequence: number;
}

/** Idle wizard progress used before the first backend snapshot arrives. */
export const EMPTY_WIZARD_PROGRESS: WizardProgress = {
  attempt: 0,
  stage: 'idle',
  retryable: false,
  updatedAtMs: 0,
  sequence: 0,
};

// ─── Snapshot ──────────────────────────────────────────────────────────────

/** A single active ADB session (USB or WiFi). */
export interface ActiveSession {
  id: string;
  transport: 'usb' | 'wifi' | 'emulator';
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
  /** Persistent UiAutomator2 server status (absent until tracked). */
  uiAutomator?: UiAutomatorStatus;
  /** Active scrcpy live-preview session on this device. */
  scrcpy?: ScrcpySessionStatus;
  /** Granular startup progress for an in-flight live-preview start. */
  scrcpyStartup?: ScrcpyStartupStatus;
}

/** Active scrcpy live-preview session status reported by the backend. */
export interface ScrcpySessionStatus {
  /** Physical video width reported by the device. */
  width: number;
  /** Physical video height reported by the device. */
  height: number;
  /** Version of the scrcpy server pushed to the device. */
  version: string;
}

/** Granular live-preview startup phase reported by the backend. */
export type ScrcpyStartupPhase = 'waitingForDevice' | 'booting' | 'starting' | 'error';

/** Startup progress of a live-preview session for one device serial. */
export interface ScrcpyStartupStatus {
  /** Current startup phase. */
  phase: ScrcpyStartupPhase;
  /** Optional detail — the failure message when `phase` is `error`. */
  detail?: string;
}

/** Lifecycle state of the on-device UiAutomator2 server. */
export type UiAutomatorState =
  | 'stopped'
  | 'installing'
  | 'starting'
  | 'running'
  | 'error'
  | 'disabled';

/** Per-device UiAutomator2 server status reported by the backend. */
export interface UiAutomatorStatus {
  state: UiAutomatorState;
  version?: string;
  localPort?: number;
  message?: string;
}

/** A single Android Virtual Device as reported by the backend emulator cache. */
export interface EmulatorAvd {
  name: string;
  path: string | null;
  target: string | null;
  based: string | null;
  tagAbi: string | null;
  running: boolean;
  /** Serial of the running instance (e.g. "emulator-5554"), if running. */
  serial: string | null;
}

/** A single invocation history entry for a tool. */
interface ToolInvocationEntry {
  invocationId: number;
  agentId?: string;
  agentLabel?: string;
  startedAt: number;
  endedAt: number;
  elapsedMs: number;
  success: boolean;
  requestArgs?: Record<string, unknown>;
  result?: Record<string, unknown>;
}

/** An active MCP tool with its realtime state and history. */
export interface ActiveTool {
  name: string;
  description: string;
  activeInvocations: number;
  inUse: boolean;
  lastStartedAt?: number;
  lastFinishedAt?: number;
  lastRequestArgs?: Record<string, unknown>;
  lastResult?: Record<string, unknown>;
  invocationHistory?: ToolInvocationEntry[];
}

/** An AI agent currently connected to the MCP server. */
export interface AiAgent {
  id: string;
  label: string;
  activeInvocations: number;
  activeTools: string[];
  inUse: boolean;
  lastSeenAt: number;
}

/** A tool progress event (e.g. file transfer progress). */
export interface ToolProgressEntry {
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

/**
 * The complete diagnostic snapshot received from the server via
 * bootstrap, channel events, or polling.
 */
export interface Snapshot {
  phase: SetupPhase;
  statusLevel: SetupStatusLevel;
  statusMessage: string;
  elapsedMs: number;
  timeoutMs: number;
  logs: string[];
  highlightConnectManual: boolean;
  showConnectStep: boolean;
  transport: TransportChoice;
  pairingMethod: PairingMethodChoice;
  suggestedConnectAddress?: string;
  /** Pairing endpoint (`ip:port`) auto-detected via the phone's
   * `_adb-tls-pairing._tcp` mDNS advertisement — pre-fills the manual
   * pairing form; only the 6-digit code still needs typing. */
  suggestedPairingAddress?: string;
  /** Structured wireless pairing/connection state machine progress. */
  wizardProgress: WizardProgress;
  activeSessions: ActiveSession[];
  activeTools: ActiveTool[];
  aiAgents: AiAgent[];
  toolProgress?: ToolProgressEntry[];
  /** Runtime toggle for the persistent UiAutomator2 server feature. */
  uiAutomatorEnabled: boolean;
}

/** Bootstrap payload received on initial page load. */
export interface BootstrapPayload {
  qrImageDataUrl: string;
  serviceName: string;
  appVersion?: string;
  adb?: {
    installed: boolean;
    version?: string;
    message?: string;
  };
  diagnostics: Snapshot;
}

/** ADB runtime info (installed status, version, message, path, pid, host, port). */
export interface AdbRuntime {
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

// ─── Parsed log entry ──────────────────────────────────────────────────────

/** A parsed log line with timestamp, level, and translated message. */
export interface ParsedLogEntry {
  id: string;
  level: string;
  terminalSeverity: string | null;
  /**
   * Component the line came from — the first `[TAG]` prefix in the raw
   * message, normalized to its top-level segment (`scrcpy_manager::…` →
   * `scrcpy_manager`). `LOG_COMPONENT_OTHER` when the line carries no tag.
   */
  component: string;
  message: string;
  localizedDate: string;
  localizedTime: string;
  raw: string;
}

// ─── Constants ─────────────────────────────────────────────────────────────

/** Minimum time the connect-lookup info alert stays visible (ms). */
export const CONNECT_LOOKUP_INFO_MIN_VISIBLE_MS = 2000;

/** Fade-out duration for the connect-lookup info alert (ms). */
export const CONNECT_LOOKUP_INFO_FADE_OUT_MS = 320;

/**
 * Failsafe upper bound for the "starting emulator" busy state (ms). The
 * pending state normally clears much earlier — as soon as the pushed AVD
 * list reports the emulator as `running` (a few seconds after the
 * `emulators.start` command returns, because the backend resolves as soon
 * as the emulator process is spawned, before ADB sees the new serial).
 */
export const EMULATOR_START_PENDING_TIMEOUT_MS = 120_000;

/**
 * Failsafe upper bound for the "stopping emulator" busy state (ms). Same
 * idea as {@link EMULATOR_START_PENDING_TIMEOUT_MS} — the pending state
 * clears once the pushed AVD list reports the emulator as stopped.
 */
export const EMULATOR_STOP_PENDING_TIMEOUT_MS = 30_000;

/** Empty snapshot used as the initial state and fallback. */
export const EMPTY_SNAPSHOT: Snapshot = {
  phase: 'init',
  statusLevel: 'info',
  statusMessage: '',
  elapsedMs: 0,
  timeoutMs: 0,
  logs: [],
  highlightConnectManual: false,
  showConnectStep: false,
  transport: null,
  pairingMethod: null,
  wizardProgress: EMPTY_WIZARD_PROGRESS,
  activeSessions: [],
  activeTools: [],
  aiAgents: [],
  toolProgress: [],
  uiAutomatorEnabled: true,
};
