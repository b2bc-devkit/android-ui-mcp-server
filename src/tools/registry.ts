/**
 * Tool Registry - Central registration of all MCP tools
 */

// ADB Tools
import { devicesTool, executeDevices, DevicesArgs } from './adb/devices.js';
import { shellTool, executeShell, ShellArgs } from './adb/shell.js';
import { runAsShellTool, executeRunAsShell, RunAsShellArgs } from './adb/runAsShell.js';
import { installTool, executeInstall, InstallArgs } from './adb/install.js';
import { hotReloadTool, executeHotReload, HotReloadArgs } from './adb/hotReload.js';
import { uninstallTool, executeUninstall, UninstallArgs } from './adb/uninstall.js';
import { pushTool, executePush, PushArgs } from './adb/push.js';
import { pullTool, executePull, PullArgs } from './adb/pull.js';
import { screenshotTool, executeScreenshot, ScreenshotArgs } from './adb/screenshot.js';
import { logcatTool, executeLogcat, LogcatArgs } from './adb/logcat.js';
import { appLogsTool, executeAppLogs, AppLogsArgs } from './adb/appLogs.js';
import { wifiConnectTool, wifiDisconnectTool, executeWifiConnect, executeWifiDisconnect, WifiConnectArgs, WifiDisconnectArgs } from './adb/wifi.js';

// UI Tools - Basic
import { getUiTreeTool, executeGetUiTree, GetUiTreeArgs } from './ui/getUiTree.js';
import { clickTool, executeClick, ClickArgs } from './ui/click.js';
import { inputTextTool, executeInputText, InputTextArgs } from './ui/inputText.js';
import { swipeTool, executeSwipe, SwipeArgs } from './ui/swipe.js';
import { launchAppTool, executeLaunchApp, LaunchAppArgs } from './ui/launchApp.js';
import { waitForElementTool, executeWaitForElement, WaitForElementArgs } from './ui/waitForElement.js';
import { findElementsTool, executeFindElements, FindElementsArgs } from './ui/findElements.js';
import { pressKeyTool, executePressKey, PressKeyArgs } from './ui/pressKey.js';

// UI Tools - Advanced
import { screenshotElementTool, executeScreenshotElement, ScreenshotElementArgs } from './ui/screenshotElement.js';
import { highlightElementTool, executeHighlightElement, HighlightElementArgs } from './ui/highlightElement.js';
import { getCurrentActivityTool, executeGetCurrentActivity, GetCurrentActivityArgs } from './ui/getCurrentActivity.js';
import { backTool, homeTool, recentAppsTool, executeBack, executeHome, executeRecentApps, SystemButtonArgs } from './ui/systemButtons.js';
import { clearTextTool, executeClearText, ClearTextArgs } from './ui/clearText.js';
import { scrollToTool, executeScrollTo, ScrollToArgs } from './ui/scrollTo.js';
import { waitForActivityTool, executeWaitForActivity, WaitForActivityArgs } from './ui/waitForActivity.js';
import { getDeviceInfoTool, executeGetDeviceInfo, GetDeviceInfoArgs } from './ui/getDeviceInfo.js';
import { rotateTool, executeRotate, RotateArgs } from './ui/rotate.js';
import { recordActionsTool, playActionsTool, executeRecordActions, executePlayActions, RecordActionsArgs, PlayActionsArgs } from './ui/recordPlayActions.js';
import { findByImageTool, executeFindByImage, FindByImageArgs } from './ui/findByImage.js';
import { ocrTool, executeOcr, OcrArgs } from './ui/ocr.js';
import { webviewTool, executeWebview, WebviewArgs } from './ui/webview.js';
import { clickByTextTool, executeClickByText, ClickByTextArgs } from './ui/clickByText.js';
import { getElementBoundsTool, executeGetElementBounds, GetElementBoundsArgs } from './ui/getElementBounds.js';
import { screenshotRegionTool, executeScreenshotRegion, ScreenshotRegionArgs } from './ui/screenshotRegion.js';
import { getClipboardTool, executeGetClipboard, GetClipboardArgs, setClipboardTool, executeSetClipboard, SetClipboardArgs } from './ui/clipboard.js';
import { getAppInfoTool, executeGetAppInfo, GetAppInfoArgs } from './adb/getAppInfo.js';
import { getMemoryUsageTool, executeGetMemoryUsage, GetMemoryUsageArgs } from './adb/getMemoryUsage.js';
import {
  pwClickTool,
  executePwClick,
  PwClickArgs,
  pwFillTool,
  executePwFill,
  PwFillArgs,
  pwPressTool,
  executePwPress,
  PwPressArgs,
  pwWaitForSelectorTool,
  executePwWaitForSelector,
  PwWaitForSelectorArgs,
  pwQuerySelectorTool,
  executePwQuerySelector,
  PwQuerySelectorArgs,
  pwQuerySelectorAllTool,
  executePwQuerySelectorAll,
  PwQuerySelectorAllArgs,
  pwEvalTool,
  executePwEval,
  PwEvalArgs,
  pwGetTextTool,
  executePwGetText,
  PwGetTextArgs,
  pwSetValueTool,
  executePwSetValue,
  PwSetValueArgs,
  pwGetReactTreeTool,
  executePwGetReactTree,
  PwGetReactTreeArgs,
  pwSelectReactComponentTool,
  executePwSelectReactComponent,
  PwSelectReactComponentArgs,
  pwWaitForReactUpdateTool,
  executePwWaitForReactUpdate,
  PwWaitForReactUpdateArgs,
  pwReactClickTool,
  executePwReactClick,
  PwReactClickArgs,
  pwGetReactFiberKeyTool,
  executePwGetReactFiberKey,
  PwGetReactFiberKeyArgs,
  pwPollEvalTool,
  executePwPollEval,
  PwPollEvalArgs,
  pwWaitForTextChangeTool,
  executePwWaitForTextChange,
  PwWaitForTextChangeArgs,
  pwReactSetInputTool,
  executePwReactSetInput,
  PwReactSetInputArgs,
  pwHealthCheckTool,
  executePwHealthCheck,
  PwHealthCheckArgs,
  pwFindInteractiveTool,
  executePwFindInteractive,
  PwFindInteractiveArgs,
  pwDumpReactTreeTool,
  executePwDumpReactTree,
  PwDumpReactTreeArgs
} from './pw/playwright.js';
import {
  pwScrollTool,
  executePwScroll,
  PwScrollArgs,
  pwScrollToTool,
  executePwScrollTo,
  PwScrollToArgs,
  pwScrollIntoViewTool,
  executePwScrollIntoView,
  PwScrollIntoViewArgs
} from './pw/scroll.js';
import { pwGetConsoleLogTool, executePwGetConsoleLog, PwGetConsoleLogArgs, pwClearConsoleLogTool, executePwClearConsoleLog, PwClearConsoleLogArgs } from './pw/consoleLog.js';
import { pwWaitForNetworkIdleTool, executePwWaitForNetworkIdle, PwWaitForNetworkIdleArgs } from './pw/waitForNetworkIdle.js';
import { pwInjectScriptTool, executePwInjectScript, PwInjectScriptArgs } from './pw/injectScript.js';
import { pwGetPageInfoTool, executePwGetPageInfo, PwGetPageInfoArgs } from './pw/pageInfo.js';
import { grantPermissionTool, executeGrantPermission, GrantPermissionArgs } from './ui/grantPermission.js';
import { dismissDialogTool, executeDismissDialog, DismissDialogArgs } from './ui/dismissDialog.js';
import { setPermissionTool, executeSetPermission, SetPermissionArgs } from './adb/setPermission.js';
import { clearAppDataTool, executeClearAppData, ClearAppDataArgs } from './adb/clearAppData.js';
import { forwardPortTool, executeForwardPort, ForwardPortArgs, reversePortTool, executeReversePort, ReversePortArgs } from './adb/portForward.js';
import { startActivityTool, executeStartActivity, StartActivityArgs, broadcastIntentTool, executeBroadcastIntent, BroadcastIntentArgs } from './adb/startActivity.js';
import { getPermissionsTool, executeGetPermissions, GetPermissionsArgs } from './adb/getPermissions.js';
import { getClickableElementsTool, executeGetClickableElements, GetClickableElementsArgs } from './ui/getClickableElements.js';
import { getToolInvocationContext, runWithToolInvocationContext } from './invocationContext.js';

export interface ToolDefinition {
  name: string;
  description: string;
  inputSchema: {
    type: 'object';
    properties: Record<string, unknown>;
    required: string[];
  };
}

export type ToolExecutor = (args: Record<string, unknown>) => Promise<object>;

export interface RegisteredTool {
  definition: ToolDefinition;
  execute: ToolExecutor;
}

export interface ToolExecutionOptions {
  agentId?: string;
  agentLabel?: string;
}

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

export function setToolActivityReporter(reporter: ((event: ToolActivityEvent) => void) | null): void {
  toolActivityReporter = reporter;
}

let toolInvocationCounter = 0;

const TOOL_PROGRESS_LOG_INTERVAL_MS = Number.isFinite(Number(process.env.MCP_TOOL_PROGRESS_LOG_INTERVAL_MS))
  ? Math.max(1000, Number(process.env.MCP_TOOL_PROGRESS_LOG_INTERVAL_MS))
  : 5000;

const TOOL_HANG_WARNING_MS = Number.isFinite(Number(process.env.MCP_TOOL_HANG_WARNING_MS))
  ? Math.max(1000, Number(process.env.MCP_TOOL_HANG_WARNING_MS))
  : 15000;

function redactValue(value: unknown, depth = 0): unknown {
  if (depth > 4) return '[MAX_DEPTH]';

  if (value === null || value === undefined) return value;
  if (typeof value === 'string') {
    return value.length > 400 ? `${value.slice(0, 400)}...<truncated:${value.length - 400}>` : value;
  }
  if (typeof value === 'number' || typeof value === 'boolean') return value;

  if (Array.isArray(value)) {
    if (value.length > 40) {
      return [
        ...value.slice(0, 40).map((entry) => redactValue(entry, depth + 1)),
        `...<truncated:${value.length - 40}>`
      ];
    }
    return value.map((entry) => redactValue(entry, depth + 1));
  }

  if (typeof value === 'object') {
    const source = value as Record<string, unknown>;
    const output: Record<string, unknown> = {};
    for (const [key, entryValue] of Object.entries(source)) {
      if (/(password|token|secret|api[-_]?key|authorization|cookie|pairingcode)/i.test(key)) {
        output[key] = '[REDACTED]';
        continue;
      }
      output[key] = redactValue(entryValue, depth + 1);
    }
    return output;
  }

  return String(value);
}

function safeJson(value: unknown, fallback = '<unserializable>'): string {
  try {
    return JSON.stringify(value);
  } catch {
    return fallback;
  }
}

function summarizeArgs(args: Record<string, unknown>): string {
  const redacted = redactValue(args);
  const raw = safeJson(redacted, '{}');
  if (raw.length <= 1200) return raw;
  return `${raw.slice(0, 1200)}...<truncated:${raw.length - 1200}>`;
}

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

function formatErrorForLog(error: unknown): string {
  if (error instanceof Error) {
    const payload: Record<string, unknown> = {
      name: error.name,
      message: error.message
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

// All registered tools
export const tools: RegisteredTool[] = [
  // ADB Tools
  {
    definition: devicesTool,
    execute: (args) => executeDevices(args as unknown as DevicesArgs)
  },
  {
    definition: shellTool,
    execute: (args) => executeShell(args as unknown as ShellArgs)
  },
  {
    definition: runAsShellTool,
    execute: (args) => executeRunAsShell(args as unknown as RunAsShellArgs)
  },
  {
    definition: installTool,
    execute: (args) => executeInstall(args as unknown as InstallArgs)
  },
  {
    definition: hotReloadTool,
    execute: (args) => executeHotReload(args as unknown as HotReloadArgs)
  },
  {
    definition: uninstallTool,
    execute: (args) => executeUninstall(args as unknown as UninstallArgs)
  },
  {
    definition: pushTool,
    execute: (args) => executePush(args as unknown as PushArgs)
  },
  {
    definition: pullTool,
    execute: (args) => executePull(args as unknown as PullArgs)
  },
  {
    definition: screenshotTool,
    execute: (args) => executeScreenshot(args as unknown as ScreenshotArgs)
  },
  {
    definition: logcatTool,
    execute: (args) => executeLogcat(args as unknown as LogcatArgs)
  },
  {
    definition: appLogsTool,
    execute: (args) => executeAppLogs(args as unknown as AppLogsArgs)
  },
  {
    definition: wifiConnectTool,
    execute: (args) => executeWifiConnect(args as unknown as WifiConnectArgs)
  },
  {
    definition: wifiDisconnectTool,
    execute: (args) => executeWifiDisconnect(args as unknown as WifiDisconnectArgs)
  },
  
  // UI Automation Tools - Basic
  {
    definition: getUiTreeTool,
    execute: (args) => executeGetUiTree(args as unknown as GetUiTreeArgs)
  },
  {
    definition: clickTool,
    execute: (args) => executeClick(args as unknown as ClickArgs)
  },
  {
    definition: inputTextTool,
    execute: (args) => executeInputText(args as unknown as InputTextArgs)
  },
  {
    definition: swipeTool,
    execute: (args) => executeSwipe(args as unknown as SwipeArgs)
  },
  {
    definition: launchAppTool,
    execute: (args) => executeLaunchApp(args as unknown as LaunchAppArgs)
  },
  {
    definition: waitForElementTool,
    execute: (args) => executeWaitForElement(args as unknown as WaitForElementArgs)
  },
  {
    definition: findElementsTool,
    execute: (args) => executeFindElements(args as unknown as FindElementsArgs)
  },
  {
    definition: pressKeyTool,
    execute: (args) => executePressKey(args as unknown as PressKeyArgs)
  },
  
  // UI Automation Tools - Advanced
  {
    definition: screenshotElementTool,
    execute: (args) => executeScreenshotElement(args as unknown as ScreenshotElementArgs)
  },
  {
    definition: highlightElementTool,
    execute: (args) => executeHighlightElement(args as unknown as HighlightElementArgs)
  },
  {
    definition: getCurrentActivityTool,
    execute: (args) => executeGetCurrentActivity(args as unknown as GetCurrentActivityArgs)
  },
  {
    definition: backTool,
    execute: (args) => executeBack(args as unknown as SystemButtonArgs)
  },
  {
    definition: homeTool,
    execute: (args) => executeHome(args as unknown as SystemButtonArgs)
  },
  {
    definition: recentAppsTool,
    execute: (args) => executeRecentApps(args as unknown as SystemButtonArgs)
  },
  {
    definition: clearTextTool,
    execute: (args) => executeClearText(args as unknown as ClearTextArgs)
  },
  {
    definition: scrollToTool,
    execute: (args) => executeScrollTo(args as unknown as ScrollToArgs)
  },
  {
    definition: waitForActivityTool,
    execute: (args) => executeWaitForActivity(args as unknown as WaitForActivityArgs)
  },
  {
    definition: getDeviceInfoTool,
    execute: (args) => executeGetDeviceInfo(args as unknown as GetDeviceInfoArgs)
  },
  {
    definition: rotateTool,
    execute: (args) => executeRotate(args as unknown as RotateArgs)
  },
  {
    definition: recordActionsTool,
    execute: (args) => executeRecordActions(args as unknown as RecordActionsArgs)
  },
  {
    definition: playActionsTool,
    execute: (args) => executePlayActions(args as unknown as PlayActionsArgs)
  },
  {
    definition: findByImageTool,
    execute: (args) => executeFindByImage(args as unknown as FindByImageArgs)
  },
  {
    definition: ocrTool,
    execute: (args) => executeOcr(args as unknown as OcrArgs)
  },
  {
    definition: webviewTool,
    execute: (args) => executeWebview(args as unknown as WebviewArgs)
  },
  {
    definition: clickByTextTool,
    execute: (args) => executeClickByText(args as unknown as ClickByTextArgs)
  },
  {
    definition: getElementBoundsTool,
    execute: (args) => executeGetElementBounds(args as unknown as GetElementBoundsArgs)
  },
  {
    definition: screenshotRegionTool,
    execute: (args) => executeScreenshotRegion(args as unknown as ScreenshotRegionArgs)
  },
  {
    definition: getClipboardTool,
    execute: (args) => executeGetClipboard(args as unknown as GetClipboardArgs)
  },
  {
    definition: setClipboardTool,
    execute: (args) => executeSetClipboard(args as unknown as SetClipboardArgs)
  },
  {
    definition: getAppInfoTool,
    execute: (args) => executeGetAppInfo(args as unknown as GetAppInfoArgs)
  },
  {
    definition: getMemoryUsageTool,
    execute: (args) => executeGetMemoryUsage(args as unknown as GetMemoryUsageArgs)
  },
  {
    definition: pwClickTool,
    execute: (args) => executePwClick(args as unknown as PwClickArgs)
  },
  {
    definition: pwFillTool,
    execute: (args) => executePwFill(args as unknown as PwFillArgs)
  },
  {
    definition: pwPressTool,
    execute: (args) => executePwPress(args as unknown as PwPressArgs)
  },
  {
    definition: pwWaitForSelectorTool,
    execute: (args) => executePwWaitForSelector(args as unknown as PwWaitForSelectorArgs)
  },
  {
    definition: pwQuerySelectorTool,
    execute: (args) => executePwQuerySelector(args as unknown as PwQuerySelectorArgs)
  },
  {
    definition: pwQuerySelectorAllTool,
    execute: (args) => executePwQuerySelectorAll(args as unknown as PwQuerySelectorAllArgs)
  },
  {
    definition: pwEvalTool,
    execute: (args) => executePwEval(args as unknown as PwEvalArgs)
  },
  {
    definition: pwGetTextTool,
    execute: (args) => executePwGetText(args as unknown as PwGetTextArgs)
  },
  {
    definition: pwSetValueTool,
    execute: (args) => executePwSetValue(args as unknown as PwSetValueArgs)
  },
  {
    definition: pwGetReactTreeTool,
    execute: (args) => executePwGetReactTree(args as unknown as PwGetReactTreeArgs)
  },
  {
    definition: pwSelectReactComponentTool,
    execute: (args) => executePwSelectReactComponent(args as unknown as PwSelectReactComponentArgs)
  },
  {
    definition: pwWaitForReactUpdateTool,
    execute: (args) => executePwWaitForReactUpdate(args as unknown as PwWaitForReactUpdateArgs)
  },
  {
    definition: pwGetConsoleLogTool,
    execute: (args) => executePwGetConsoleLog(args as unknown as PwGetConsoleLogArgs)
  },
  {
    definition: pwClearConsoleLogTool,
    execute: (args) => executePwClearConsoleLog(args as unknown as PwClearConsoleLogArgs)
  },
  {
    definition: pwWaitForNetworkIdleTool,
    execute: (args) => executePwWaitForNetworkIdle(args as unknown as PwWaitForNetworkIdleArgs)
  },
  {
    definition: pwInjectScriptTool,
    execute: (args) => executePwInjectScript(args as unknown as PwInjectScriptArgs)
  },
  {
    definition: pwGetPageInfoTool,
    execute: (args) => executePwGetPageInfo(args as unknown as PwGetPageInfoArgs)
  },
  // New ADB tools
  {
    definition: setPermissionTool,
    execute: (args) => executeSetPermission(args as unknown as SetPermissionArgs)
  },
  {
    definition: clearAppDataTool,
    execute: (args) => executeClearAppData(args as unknown as ClearAppDataArgs)
  },
  // New UI tools
  {
    definition: grantPermissionTool,
    execute: (args) => executeGrantPermission(args as unknown as GrantPermissionArgs)
  },
  {
    definition: dismissDialogTool,
    execute: (args) => executeDismissDialog(args as unknown as DismissDialogArgs)
  },
  // Port forwarding and reverse tunnels
  {
    definition: forwardPortTool,
    execute: (args) => executeForwardPort(args as unknown as ForwardPortArgs)
  },
  {
    definition: reversePortTool,
    execute: (args) => executeReversePort(args as unknown as ReversePortArgs)
  },
  // Activity and broadcast intent
  {
    definition: startActivityTool,
    execute: (args) => executeStartActivity(args as unknown as StartActivityArgs)
  },
  {
    definition: broadcastIntentTool,
    execute: (args) => executeBroadcastIntent(args as unknown as BroadcastIntentArgs)
  },
  // Permission inspection
  {
    definition: getPermissionsTool,
    execute: (args) => executeGetPermissions(args as unknown as GetPermissionsArgs)
  },
  // Clickable elements shortcut
  {
    definition: getClickableElementsTool,
    execute: (args) => executeGetClickableElements(args as unknown as GetClickableElementsArgs)
  },
  // Playwright: React-specific tools
  {
    definition: pwReactClickTool,
    execute: (args) => executePwReactClick(args as unknown as PwReactClickArgs)
  },
  {
    definition: pwGetReactFiberKeyTool,
    execute: (args) => executePwGetReactFiberKey(args as unknown as PwGetReactFiberKeyArgs)
  },
  {
    definition: pwPollEvalTool,
    execute: (args) => executePwPollEval(args as unknown as PwPollEvalArgs)
  },
  {
    definition: pwWaitForTextChangeTool,
    execute: (args) => executePwWaitForTextChange(args as unknown as PwWaitForTextChangeArgs)
  },
  {
    definition: pwReactSetInputTool,
    execute: (args) => executePwReactSetInput(args as unknown as PwReactSetInputArgs)
  },
  {
    definition: pwHealthCheckTool,
    execute: (args) => executePwHealthCheck(args as unknown as PwHealthCheckArgs)
  },
  {
    definition: pwFindInteractiveTool,
    execute: (args) => executePwFindInteractive(args as unknown as PwFindInteractiveArgs)
  },
  {
    definition: pwDumpReactTreeTool,
    execute: (args) => executePwDumpReactTree(args as unknown as PwDumpReactTreeArgs)
  },
  // Playwright: JS scroll tools
  {
    definition: pwScrollTool,
    execute: (args) => executePwScroll(args as unknown as PwScrollArgs)
  },
  {
    definition: pwScrollToTool,
    execute: (args) => executePwScrollTo(args as unknown as PwScrollToArgs)
  },
  {
    definition: pwScrollIntoViewTool,
    execute: (args) => executePwScrollIntoView(args as unknown as PwScrollIntoViewArgs)
  }
];

/**
 * Get all tool definitions for MCP server registration
 */
export function getToolDefinitions(): ToolDefinition[] {
  return tools.map(t => t.definition);
}

/**
 * Find a tool by name
 */
export function findTool(name: string): RegisteredTool | undefined {
  return tools.find(t => t.definition.name === name);
}

/**
 * Execute a tool by name
 */
export async function executeTool(
  name: string,
  args: Record<string, unknown>,
  options?: ToolExecutionOptions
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
    args: redactValue(args || {}) as Record<string, unknown>
  });

  console.error(`${prefix} START args=${argsSummary}`);

  const progressTimer = setInterval(() => {
    const elapsedMs = Date.now() - startedAt;
    console.error(`${prefix} RUNNING elapsedMs=${elapsedMs}`);
  }, TOOL_PROGRESS_LOG_INTERVAL_MS);

  const hangWarningTimer = setTimeout(() => {
    const elapsedMs = Date.now() - startedAt;
    console.error(`[WARN][TOOL:${name}#${invocationId}] STILL_RUNNING elapsedMs=${elapsedMs} thresholdMs=${TOOL_HANG_WARNING_MS}`);
  }, TOOL_HANG_WARNING_MS);

  try {
    const result = await runWithToolInvocationContext(
      {
        id: invocationId,
        name,
        startedAt,
        agentId,
        agentLabel
      },
      () => tool.execute(args)
    );
    const elapsedMs = Date.now() - startedAt;
    console.error(`${prefix} END success=true elapsedMs=${elapsedMs} result=${summarizeResult(result)}`);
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
      result
    });
    return result;
  } catch (error: unknown) {
    const elapsedMs = Date.now() - startedAt;
    console.error(`[ERROR][TOOL:${name}#${invocationId}] END success=false elapsedMs=${elapsedMs} error=${formatErrorForLog(error)}`);
    toolActivityReporter?.({
      phase: 'end',
      invocationId,
      name,
      startedAt,
      endedAt: Date.now(),
      elapsedMs,
      success: false,
      agentId,
      agentLabel
    });
    throw error;
  } finally {
    clearInterval(progressTimer);
    clearTimeout(hangWarningTimer);
  }
}

/**
 * List all available tools
 */
export function listTools(): { name: string; description: string }[] {
  return tools.map(t => ({
    name: t.definition.name,
    description: t.definition.description
  }));
}
