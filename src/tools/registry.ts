/**
 * Tool Registry - Central registration of all MCP tools
 */

import { AppLogsTool } from './adb/AppLogsTool.js';
import { BroadcastIntentTool } from './adb/BroadcastIntentTool.js';
import { ClearAppDataTool } from './adb/ClearAppDataTool.js';
// ADB Tools (class-based)
import { DevicesTool } from './adb/DevicesTool.js';
import { ForwardPortTool } from './adb/ForwardPortTool.js';
import { GetAppInfoTool } from './adb/GetAppInfoTool.js';
import { GetMemoryUsageTool } from './adb/GetMemoryUsageTool.js';
import { GetPermissionsTool } from './adb/GetPermissionsTool.js';
import { HotReloadTool } from './adb/HotReloadTool.js';
import { InstallTool } from './adb/InstallTool.js';
import { LogcatTool } from './adb/LogcatTool.js';
import { PullTool } from './adb/PullTool.js';
import { PushTool } from './adb/PushTool.js';
import { ReversePortTool } from './adb/ReversePortTool.js';
import { RunAsShellTool } from './adb/RunAsShellTool.js';
import { ScreenshotTool } from './adb/ScreenshotTool.js';
import { SetPermissionTool } from './adb/SetPermissionTool.js';
import { ShellTool } from './adb/ShellTool.js';
import { StartActivityTool } from './adb/StartActivityTool.js';
import { UninstallTool } from './adb/UninstallTool.js';
import { WifiConnectTool } from './adb/WifiConnectTool.js';
import { WifiDisconnectTool } from './adb/WifiDisconnectTool.js';
import { getToolInvocationContext, runWithToolInvocationContext } from './invocationContext.js';
import type { McpTool } from './McpTool.js';
import { ClearConsoleLogTool } from './pw/ClearConsoleLogTool.js';
// Playwright Tools (class-based)
import { ClickTool as PwClickTool } from './pw/ClickTool.js';
import { DumpReactTreeTool } from './pw/DumpReactTreeTool.js';
import { EvalTool } from './pw/EvalTool.js';
import { FillTool } from './pw/FillTool.js';
import { FindInteractiveTool } from './pw/FindInteractiveTool.js';
import { GetConsoleLogTool } from './pw/GetConsoleLogTool.js';
import { GetPageInfoTool } from './pw/GetPageInfoTool.js';
import { GetReactFiberKeyTool } from './pw/GetReactFiberKeyTool.js';
import { GetReactTreeTool } from './pw/GetReactTreeTool.js';
import { GetTextTool } from './pw/GetTextTool.js';
import { HealthCheckTool } from './pw/HealthCheckTool.js';
import { InjectScriptTool } from './pw/InjectScriptTool.js';
import { PollEvalTool } from './pw/PollEvalTool.js';
import { PressTool } from './pw/PressTool.js';
import { QuerySelectorAllTool } from './pw/QuerySelectorAllTool.js';
import { QuerySelectorTool } from './pw/QuerySelectorTool.js';
import { ReactClickTool } from './pw/ReactClickTool.js';
import { ReactSetInputTool } from './pw/ReactSetInputTool.js';
import { ScrollIntoViewTool } from './pw/ScrollIntoViewTool.js';
import { ScrollTool } from './pw/ScrollTool.js';
import { ScrollToTool as PwScrollToTool } from './pw/ScrollToTool.js';
import { SelectReactComponentTool } from './pw/SelectReactComponentTool.js';
import { SetValueTool } from './pw/SetValueTool.js';
import { WaitForNetworkIdleTool } from './pw/WaitForNetworkIdleTool.js';
import { WaitForReactUpdateTool } from './pw/WaitForReactUpdateTool.js';
import { WaitForSelectorTool } from './pw/WaitForSelectorTool.js';
import { WaitForTextChangeTool } from './pw/WaitForTextChangeTool.js';
import { BackTool } from './ui/BackTool.js';
import { ClearTextTool } from './ui/ClearTextTool.js';
import { ClickByTextTool } from './ui/ClickByTextTool.js';
import { ClickTool } from './ui/ClickTool.js';
import { DismissDialogTool } from './ui/DismissDialogTool.js';
import { FindByImageTool } from './ui/FindByImageTool.js';
import { FindElementsTool } from './ui/FindElementsTool.js';
import { GetClickableElementsTool } from './ui/GetClickableElementsTool.js';
import { GetClipboardTool } from './ui/GetClipboardTool.js';
import { GetCurrentActivityTool } from './ui/GetCurrentActivityTool.js';
import { GetDeviceInfoTool } from './ui/GetDeviceInfoTool.js';
import { GetElementBoundsTool } from './ui/GetElementBoundsTool.js';
// UI Tools (class-based)
import { GetUiTreeTool } from './ui/GetUiTreeTool.js';
import { GrantPermissionTool } from './ui/GrantPermissionTool.js';
import { HighlightElementTool } from './ui/HighlightElementTool.js';
import { HomeTool } from './ui/HomeTool.js';
import { InputTextTool } from './ui/InputTextTool.js';
import { LaunchAppTool } from './ui/LaunchAppTool.js';
import { OcrTool } from './ui/OcrTool.js';
import { PlayActionsTool } from './ui/PlayActionsTool.js';
import { PressKeyTool } from './ui/PressKeyTool.js';
import { RecentAppsTool } from './ui/RecentAppsTool.js';
import { RecordActionsTool } from './ui/RecordActionsTool.js';
import { RotateTool } from './ui/RotateTool.js';
import { ScreenshotElementTool } from './ui/ScreenshotElementTool.js';
import { ScreenshotRegionTool } from './ui/ScreenshotRegionTool.js';
import { ScrollToTool } from './ui/ScrollToTool.js';
import { SetClipboardTool } from './ui/SetClipboardTool.js';
import { SwipeTool } from './ui/SwipeTool.js';
import { WaitForActivityTool } from './ui/WaitForActivityTool.js';
import { WaitForElementTool } from './ui/WaitForElementTool.js';
import { WebviewTool } from './ui/WebviewTool.js';

const SENSITIVE_KEY_RE = /(password|token|secret|api[-_]?key|authorization|cookie|pairingcode)/i;

/**
 * Wrap a class-based McpTool instance into the legacy RegisteredTool shape
 * ({ definition, execute }) so the rest of the registry/server code stays
 * unchanged.
 * @param tool - The class-based tool instance to wrap.
 * @returns A {@link RegisteredTool} with definition and execute function.
 */
function register(tool: McpTool): RegisteredTool {
  return {
    definition: {
      name: tool.name,
      description: tool.description,
      inputSchema: tool.inputSchema,
    },
    execute: (args) => tool.execute(args),
  };
}

/**
 * Static definition of a tool: its name, description, and JSON Schema.
 */
export interface ToolDefinition {
  name: string;
  description: string;
  inputSchema: {
    type: 'object';
    properties: Record<string, unknown>;
    required: string[];
  };
}

/**
 * A registered tool: its definition plus the executable function.
 */
export interface RegisteredTool {
  definition: ToolDefinition;
  execute: (args: Record<string, unknown>) => Promise<object>;
}

/**
 * Optional metadata passed to {@link executeTool} to identify the calling agent.
 */
export interface ToolExecutionOptions {
  agentId?: string;
  agentLabel?: string;
}

/**
 * Activity event emitted to the installed reporter at the start and end of
 * every tool invocation. Used by the admin UI for real-time monitoring.
 */
export interface ToolActivityEvent {
  phase: 'start' | 'end';
  invocationId: number;
  name: string;
  startedAt: number;
  endedAt?: number;
  elapsedMs?: number;
  success?: boolean;
  agentId?: string;
  agentLabel?: string;
  result?: object;
  args?: Record<string, unknown>;
}

let toolActivityReporter: ((event: ToolActivityEvent) => void) | null = null;

/**
 * Installs (or clears) the global tool-activity reporter.
 * @param reporter - Callback invoked on each tool start/end event, or `null` to clear.
 */
export function setToolActivityReporter(
  reporter: ((event: ToolActivityEvent) => void) | null,
): void {
  toolActivityReporter = reporter;
}

let toolInvocationCounter = 0;

/** Interval (ms) at which running tools log a "still running" heartbeat. */
const TOOL_PROGRESS_LOG_INTERVAL_MS = Number.isFinite(
  Number(process.env.MCP_TOOL_PROGRESS_LOG_INTERVAL_MS),
)
  ? Math.max(1000, Number(process.env.MCP_TOOL_PROGRESS_LOG_INTERVAL_MS))
  : 5000;

/** Threshold (ms) after which a still-running tool emits a hang warning. */
const TOOL_HANG_WARNING_MS = Number.isFinite(Number(process.env.MCP_TOOL_HANG_WARNING_MS))
  ? Math.max(1000, Number(process.env.MCP_TOOL_HANG_WARNING_MS))
  : 15000;

/**
 * Recursively redacts sensitive values (passwords, tokens, etc.) and truncates
 * long strings/arrays for safe logging.
 * @param value - The value to redact.
 * @param depth - Current recursion depth (guards against deep nesting).
 * @returns A safe-to-log copy of `value`.
 */
function redactValue(value: unknown, depth = 0): unknown {
  if (depth > 4) return '[MAX_DEPTH]';

  if (value === null || value === undefined) return value;
  if (typeof value === 'string') {
    return value.length > 400
      ? `${value.slice(0, 400)}...<truncated:${value.length - 400}>`
      : value;
  }
  if (typeof value === 'number' || typeof value === 'boolean') return value;

  if (Array.isArray(value)) {
    if (value.length > 40) {
      return [
        ...value.slice(0, 40).map((entry) => redactValue(entry, depth + 1)),
        `...<truncated:${value.length - 40}>`,
      ];
    }
    return value.map((entry) => redactValue(entry, depth + 1));
  }

  if (typeof value === 'object') {
    const source = value as Record<string, unknown>;
    const output: Record<string, unknown> = {};
    for (const [key, entryValue] of Object.entries(source)) {
      if (SENSITIVE_KEY_RE.test(key)) {
        output[key] = '[REDACTED]';
        continue;
      }
      output[key] = redactValue(entryValue, depth + 1);
    }
    return output;
  }

  return String(value);
}

/** JSON.stringify wrapper that returns `fallback` on failure instead of throwing. */
function safeJson(value: unknown, fallback = '<unserializable>'): string {
  try {
    return JSON.stringify(value);
  } catch {
    return fallback;
  }
}

/** Produces a compact, redacted JSON string of tool arguments for logging. */
function summarizeArgs(args: Record<string, unknown>): string {
  const redacted = redactValue(args);
  const raw = safeJson(redacted, '{}');
  if (raw.length <= 1200) return raw;
  return `${raw.slice(0, 1200)}...<truncated:${raw.length - 1200}>`;
}

/** Extracts a compact summary (success/error/output preview) from a tool result object. */
function summarizeResult(result: object): string {
  const record = result as Record<string, unknown>;
  const summary: Record<string, unknown> = {};

  if (typeof record.success !== 'undefined') summary.success = record.success;
  if (typeof record.error !== 'undefined') summary.error = redactValue(record.error);
  if (typeof record.message !== 'undefined') summary.message = redactValue(record.message);
  if (typeof record.serial !== 'undefined') summary.serial = record.serial;

  if (typeof record.output === 'string') {
    summary.outputPreview = record.output.slice(0, 200);
    summary.outputLength = record.output.length;
  }

  if (Object.keys(summary).length === 0) {
    summary.keys = Object.keys(record).slice(0, 20);
  }

  return safeJson(summary, '{"note":"result not serializable"}');
}

/** Formats an error (including cause and stack) as a JSON string for logging. */
function formatErrorForLog(error: unknown): string {
  if (error instanceof Error) {
    const payload: Record<string, unknown> = {
      name: error.name,
      message: error.message,
    };

    if (error.stack) payload.stack = error.stack;

    const withCause = error as Error & { cause?: unknown };
    if (typeof withCause.cause !== 'undefined') {
      payload.cause = redactValue(withCause.cause);
    }

    return safeJson(payload);
  }

  return safeJson({ error: redactValue(error) });
}

/**
 * All registered tools (instantiated from class-based tool implementations).
 * This array is the single source of truth for the MCP tool catalog.
 */
export const tools: RegisteredTool[] = [
  // ADB Tools
  register(new DevicesTool()),
  register(new ShellTool()),
  register(new RunAsShellTool()),
  register(new InstallTool()),
  register(new HotReloadTool()),
  register(new UninstallTool()),
  register(new PushTool()),
  register(new PullTool()),
  register(new ScreenshotTool()),
  register(new LogcatTool()),
  register(new AppLogsTool()),
  register(new WifiConnectTool()),
  register(new WifiDisconnectTool()),

  // UI Automation Tools - Basic
  register(new GetUiTreeTool()),
  register(new ClickTool()),
  register(new InputTextTool()),
  register(new SwipeTool()),
  register(new LaunchAppTool()),
  register(new WaitForElementTool()),
  register(new FindElementsTool()),
  register(new PressKeyTool()),

  // UI Automation Tools - Advanced
  register(new ScreenshotElementTool()),
  register(new HighlightElementTool()),
  register(new GetCurrentActivityTool()),
  register(new BackTool()),
  register(new HomeTool()),
  register(new RecentAppsTool()),
  register(new ClearTextTool()),
  register(new ScrollToTool()),
  register(new WaitForActivityTool()),
  register(new GetDeviceInfoTool()),
  register(new RotateTool()),
  register(new RecordActionsTool()),
  register(new PlayActionsTool()),
  register(new FindByImageTool()),
  register(new OcrTool()),
  register(new WebviewTool()),
  register(new ClickByTextTool()),
  register(new GetElementBoundsTool()),
  register(new ScreenshotRegionTool()),
  register(new GetClipboardTool()),
  register(new SetClipboardTool()),
  register(new GetAppInfoTool()),
  register(new GetMemoryUsageTool()),
  register(new PwClickTool()),
  register(new FillTool()),
  register(new PressTool()),
  register(new WaitForSelectorTool()),
  register(new QuerySelectorTool()),
  register(new QuerySelectorAllTool()),
  register(new EvalTool()),
  register(new GetTextTool()),
  register(new SetValueTool()),
  register(new GetReactTreeTool()),
  register(new SelectReactComponentTool()),
  register(new WaitForReactUpdateTool()),
  register(new GetConsoleLogTool()),
  register(new ClearConsoleLogTool()),
  register(new WaitForNetworkIdleTool()),
  register(new InjectScriptTool()),
  register(new GetPageInfoTool()),
  // New ADB tools
  register(new SetPermissionTool()),
  register(new ClearAppDataTool()),
  // New UI tools
  register(new GrantPermissionTool()),
  register(new DismissDialogTool()),
  // Port forwarding and reverse tunnels
  register(new ForwardPortTool()),
  register(new ReversePortTool()),
  // Activity and broadcast intent
  register(new StartActivityTool()),
  register(new BroadcastIntentTool()),
  // Permission inspection
  register(new GetPermissionsTool()),
  // Clickable elements shortcut
  register(new GetClickableElementsTool()),
  // Playwright: React-specific tools
  register(new ReactClickTool()),
  register(new GetReactFiberKeyTool()),
  register(new PollEvalTool()),
  register(new WaitForTextChangeTool()),
  register(new ReactSetInputTool()),
  register(new HealthCheckTool()),
  register(new FindInteractiveTool()),
  register(new DumpReactTreeTool()),
  // Playwright: JS scroll tools
  register(new ScrollTool()),
  register(new PwScrollToTool()),
  register(new ScrollIntoViewTool()),
];

/**
 * Returns all tool definitions for MCP server registration.
 * @returns Array of {@link ToolDefinition} objects.
 */
export function getToolDefinitions(): ToolDefinition[] {
  return tools.map((t) => t.definition);
}

/**
 * Finds a registered tool by its MCP name.
 * @param name - The tool name (e.g. `adb_devices`).
 * @returns The matching {@link RegisteredTool}, or `undefined` if not found.
 */
export function findTool(name: string): RegisteredTool | undefined {
  return tools.find((t) => t.definition.name === name);
}

/**
 * Executes a tool by name, wrapping it with logging, progress reporting,
 * hang-detection, and activity-event emission.
 * @param name - The tool name (e.g. `adb_devices`).
 * @param args - Arguments to pass to the tool's `execute` function.
 * @param options - Optional agent identity for activity tracking.
 * @returns The result object returned by the tool.
 * @throws Error if the tool name is unknown or the tool execution throws.
 */
export async function executeTool(
  name: string,
  args: Record<string, unknown>,
  options?: ToolExecutionOptions,
): Promise<object> {
  const tool = findTool(name);

  if (!tool) {
    throw new Error(`Unknown tool: ${name}`);
  }

  const invocationId = ++toolInvocationCounter;
  const startedAt = Date.now();
  const parentContext = getToolInvocationContext();
  const agentId = options?.agentId || parentContext?.agentId;
  const agentLabel = options?.agentLabel || parentContext?.agentLabel;
  const argsSummary = summarizeArgs(args || {});
  const prefix = `[DEBUG][TOOL:${name}#${invocationId}]`;

  toolActivityReporter?.({
    phase: 'start',
    invocationId,
    name,
    startedAt,
    agentId,
    agentLabel,
    args: redactValue(args || {}) as Record<string, unknown>,
  });

  console.error(`${prefix} START args=${argsSummary}`);

  const progressTimer = setInterval(() => {
    const elapsedMs = Date.now() - startedAt;
    console.error(`${prefix} RUNNING elapsedMs=${elapsedMs}`);
  }, TOOL_PROGRESS_LOG_INTERVAL_MS);

  const hangWarningTimer = setTimeout(() => {
    const elapsedMs = Date.now() - startedAt;
    console.error(
      `[WARN][TOOL:${name}#${invocationId}] STILL_RUNNING elapsedMs=${elapsedMs} thresholdMs=${TOOL_HANG_WARNING_MS}`,
    );
  }, TOOL_HANG_WARNING_MS);

  try {
    const result = await runWithToolInvocationContext(
      {
        id: invocationId,
        name,
        startedAt,
        agentId,
        agentLabel,
      },
      () => tool.execute(args),
    );
    const elapsedMs = Date.now() - startedAt;
    console.error(
      `${prefix} END success=true elapsedMs=${elapsedMs} result=${summarizeResult(result)}`,
    );
    toolActivityReporter?.({
      phase: 'end',
      invocationId,
      name,
      startedAt,
      endedAt: Date.now(),
      elapsedMs,
      success: true,
      agentId,
      agentLabel,
      result,
    });
    return result;
  } catch (error: unknown) {
    const elapsedMs = Date.now() - startedAt;
    console.error(
      `[ERROR][TOOL:${name}#${invocationId}] END success=false elapsedMs=${elapsedMs} error=${formatErrorForLog(error)}`,
    );
    toolActivityReporter?.({
      phase: 'end',
      invocationId,
      name,
      startedAt,
      endedAt: Date.now(),
      elapsedMs,
      success: false,
      agentId,
      agentLabel,
    });
    throw error;
  } finally {
    clearInterval(progressTimer);
    clearTimeout(hangWarningTimer);
  }
}

/**
 * Lists all available tools with their names and descriptions.
 * @returns Array of `{ name, description }` objects.
 */
export function listTools(): { name: string; description: string }[] {
  return tools.map((t) => ({
    name: t.definition.name,
    description: t.definition.description,
  }));
}
