/**
 * MCP Tool: adb_app_logs
 * Retrieve comprehensive application logs including ADB, Java, WebView/React, and native C code
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const LOGCAT_THREADTIME_RE =
  /^((?:\d{4}-)?\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2}\.\d{3,6})\s+(\d+)\s+(\d+)\s+([VDIWEFAS])\s+([^:]+):\s*(.*)$/;
const LOGCAT_BRIEF_RE = /^([VDIWEFAS])\/([^(]+)\(\s*(\d+)\):\s*(.*)$/;
const RELATIVE_SINCE_RE = /^(\d+(?:\.\d+)?)(s|m|h)$/;
const WHITESPACE_SPLIT_RE = /\s+/;

export interface AppLogsArgs {
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
  /** Package name of the application to filter logs (e.g. "com.example.myapp"). */
  packageName?: string;
  /** Number of recent log lines to retrieve per category (default: 200). */
  lines?: number;
  /** Minimum log level: VERBOSE, DEBUG, INFO, WARN, ERROR, FATAL (default: DEBUG). */
  logLevel?: 'VERBOSE' | 'DEBUG' | 'INFO' | 'WARN' | 'ERROR' | 'FATAL';
  /** Include Java/Kotlin application logs (default: true). */
  includeJava?: boolean;
  /** Include WebView/React Native JavaScript console logs (default: true). */
  includeWebView?: boolean;
  /** Include native C/C++ code logs — NDK, libc, art (default: true). */
  includeNative?: boolean;
  /** Include system logs related to the app — ActivityManager, etc. (default: true). */
  includeSystem?: boolean;
  /** Include crash logs and stack traces (default: true). */
  includeCrashes?: boolean;
  /** Get logs since this timestamp ("MM-DD HH:MM:SS.mmm" or relative like "1h", "30m", "5s"). */
  since?: string;
  /** When true, only return logs since the last call for this package. */
  sinceLastCall?: boolean;
  /** Clear logcat buffer before reading (default: false). */
  clear?: boolean;
}

interface LogEntry {
  /** Log timestamp string (format depends on logcat mode). */
  timestamp: string;
  /** Process ID of the logging process. */
  pid: string;
  /** Thread ID of the logging thread. */
  tid: string;
  /** Single-character log level (V, D, I, W, E, F, A, S). */
  level: string;
  /** Log tag string. */
  tag: string;
  /** Log message body. */
  message: string;
  /** The original raw log line. */
  raw: string;
}

interface CategorizedLogs {
  /** Java/Kotlin application logs. */
  java: LogEntry[];
  /** WebView/React Native JavaScript console logs. */
  webview: LogEntry[];
  /** Native C/C++ code logs. */
  native: LogEntry[];
  /** System logs (ActivityManager, PackageManager, etc.). */
  system: LogEntry[];
  /** Crash logs and stack traces. */
  crashes: LogEntry[];
  /** Uncategorized logs. */
  other: LogEntry[];
}

// Log level priority mapping
const LOG_LEVELS: Record<string, number> = {
  V: 1, // VERBOSE
  D: 2, // DEBUG
  I: 3, // INFO
  W: 4, // WARN
  E: 5, // ERROR
  F: 6, // FATAL
  A: 6, // ASSERT (same as FATAL)
};

const LEVEL_MAP: Record<string, string> = {
  VERBOSE: 'V',
  DEBUG: 'D',
  INFO: 'I',
  WARN: 'W',
  ERROR: 'E',
  FATAL: 'F',
};

// Tags for categorization
const WEBVIEW_TAGS = [
  'chromium',
  'WebViewChromium',
  'WebView',
  'ConsoleMessage',
  'WebViewConsole',
  'ReactNative',
  'ReactNativeJS',
  'RN',
  'JSC',
  'Hermes',
  'CordovaLog',
  'CordovaWebViewClient',
  'CordovaActivity',
  'PhoneGap',
  'CapacitorConsole',
  'Capacitor',
  'IonicWebView',
];

const NATIVE_TAGS = [
  'DEBUG',
  'libc',
  'libc++',
  'art',
  'dalvikvm',
  'native',
  'ndk',
  'JNI',
  'Signal',
  'backtrace',
  'crash',
  'Fatal signal',
  'SIGABRT',
  'SIGSEGV',
  'SIGBUS',
  'linker',
];

const SYSTEM_TAGS = [
  'ActivityManager',
  'ActivityThread',
  'PackageManager',
  'WindowManager',
  'Process',
  'System',
  'SystemServer',
  'Zygote',
  'AndroidRuntime',
  'InputDispatcher',
  'InputReader',
];

const CRASH_INDICATORS = [
  'FATAL EXCEPTION',
  'java.lang.RuntimeException',
  'java.lang.NullPointerException',
  'java.lang.IllegalStateException',
  'java.lang.IllegalArgumentException',
  'java.lang.OutOfMemoryError',
  'java.lang.StackOverflowError',
  'java.lang.ClassNotFoundException',
  'java.lang.NoSuchMethodError',
  'java.lang.UnsatisfiedLinkError',
  'Native crash',
  'Fatal signal',
  'ANR in',
  'SIGABRT',
  'SIGSEGV',
  'Caused by:',
  'at android.',
  'at java.',
  'at kotlin.',
];

/**
 * Parses a single logcat line into a structured LogEntry.
 * Supports both threadtime format (with timestamp) and brief format (without).
 * @param line - A single raw logcat line.
 * @returns The parsed LogEntry, or null if the line doesn't match any known format.
 */
function parseLogLine(line: string): LogEntry | null {
  // Standard logcat threadtime format: [YYYY-]MM-DD HH:MM:SS.mmm[uuu] PID TID LEVEL TAG: MESSAGE
  // Android 16 (API 36) adds the full year: YYYY-MM-DD HH:MM:SS.mmmmmm
  // \d{3,6} handles both milliseconds (3 digits) and microseconds (6 digits, Android 9+)
  // [VDIWEFAS] covers all known log levels including Silent introduced in newer Android
  const match = line.match(LOGCAT_THREADTIME_RE);

  if (match) {
    return {
      timestamp: match[1],
      pid: match[2],
      tid: match[3],
      level: match[4],
      tag: match[5].trim(),
      message: match[6],
      raw: line,
    };
  }

  // Try alternative brief format without timestamp: LEVEL/TAG(PID): MESSAGE
  const altMatch = line.match(LOGCAT_BRIEF_RE);
  if (altMatch) {
    return {
      timestamp: '',
      pid: altMatch[3].trim(),
      tid: '',
      level: altMatch[1],
      tag: altMatch[2].trim(),
      message: altMatch[4],
      raw: line,
    };
  }

  return null;
}

/**
 * Categorizes a log entry into one of the CategorizedLogs buckets.
 * Checks crash indicators first, then WebView, native, system, and package-name tags.
 * @param entry - The parsed log entry to categorize.
 * @param packageName - Optional package name for Java log matching.
 * @returns The category key: 'crashes', 'webview', 'native', 'system', 'java', or 'other'.
 */
function categorizeLog(entry: LogEntry, packageName?: string): keyof CategorizedLogs {
  const tag = entry.tag.toLowerCase();
  const message = entry.message.toLowerCase();
  const fullText = `${entry.tag} ${entry.message}`;

  // Check for crashes first (highest priority)
  for (const indicator of CRASH_INDICATORS) {
    if (fullText.includes(indicator) || entry.raw.includes(indicator)) {
      return 'crashes';
    }
  }

  // Check WebView/React Native tags
  for (const webviewTag of WEBVIEW_TAGS) {
    if (tag.includes(webviewTag.toLowerCase()) || entry.tag === webviewTag) {
      return 'webview';
    }
  }

  // Check native/C tags
  for (const nativeTag of NATIVE_TAGS) {
    if (tag.includes(nativeTag.toLowerCase()) || entry.tag === nativeTag) {
      return 'native';
    }
  }

  // Check system tags
  for (const systemTag of SYSTEM_TAGS) {
    if (tag.includes(systemTag.toLowerCase()) || entry.tag === systemTag) {
      return 'system';
    }
  }

  // If package name specified, check if tag or message contains it
  if (packageName) {
    const pkgLower = packageName.toLowerCase();
    const pkgShort = pkgLower.split('.').pop() || '';
    if (tag.includes(pkgLower) || tag.includes(pkgShort) || message.includes(pkgLower)) {
      return 'java';
    }
  }

  // Default Java/Application logs (most common)
  return 'java';
}

/**
 * Filters log entries by minimum log level priority.
 * @param entries - Array of parsed log entries.
 * @param minLevel - Single-character minimum level (e.g. 'D' for DEBUG).
 * @returns Filtered array containing only entries at or above the minimum level.
 */
function filterByLevel(entries: LogEntry[], minLevel: string): LogEntry[] {
  const minPriority = LOG_LEVELS[minLevel] || 2;
  return entries.filter((entry) => (LOG_LEVELS[entry.level] || 0) >= minPriority);
}

// Per-package last-call timestamps for sinceLastCall support
const lastCallTimestamps = new Map<string, string>();

/**
 * Convert a relative since value like "30m" or "1h" to an absolute logcat -T timestamp.
 * Returns the value unchanged if it already looks like an absolute timestamp.
 */
function resolveSinceTimestamp(since: string): string {
  const relative = since.match(RELATIVE_SINCE_RE);
  if (!relative) return since; // already absolute
  const amount = parseFloat(relative[1]);
  const unit = relative[2];
  const msMap: Record<string, number> = { s: 1000, m: 60000, h: 3600000 };
  const ts = new Date(Date.now() - amount * msMap[unit]);
  const mm = String(ts.getMonth() + 1).padStart(2, '0');
  const dd = String(ts.getDate()).padStart(2, '0');
  const hh = String(ts.getHours()).padStart(2, '0');
  const min = String(ts.getMinutes()).padStart(2, '0');
  const ss = String(ts.getSeconds()).padStart(2, '0');
  const ms = String(ts.getMilliseconds()).padStart(3, '0');
  return `${mm}-${dd} ${hh}:${min}:${ss}.${ms}`;
}

/**
 * Generates a logcat-format timestamp string for the current time.
 * @returns Timestamp in "MM-DD HH:MM:SS.mmm" format.
 */
function nowLogcatTimestamp(): string {
  const ts = new Date();
  const mm = String(ts.getMonth() + 1).padStart(2, '0');
  const dd = String(ts.getDate()).padStart(2, '0');
  const hh = String(ts.getHours()).padStart(2, '0');
  const min = String(ts.getMinutes()).padStart(2, '0');
  const ss = String(ts.getSeconds()).padStart(2, '0');
  const ms = String(ts.getMilliseconds()).padStart(3, '0');
  return `${mm}-${dd} ${hh}:${min}:${ss}.${ms}`;
}

/**
 * Implements the `adb_app_logs` MCP tool.
 * Retrieves comprehensive application logs including ADB, Java, WebView/React, and native C code.
 */
export class AppLogsTool implements McpTool {
  readonly name = 'adb_app_logs';
  readonly description = `Get comprehensive logs from an Android application.

This tool retrieves logs from multiple sources:
- **Java/Kotlin code**: Application logs from Java/Kotlin code (Log.d, Log.e, etc.)
- **WebView/React**: JavaScript console logs from WebViews and React Native
- **Native/C code**: NDK and native library logs (libc, art, DEBUG)
- **System**: General system logs related to the app

Filter by package name to focus on a specific application's logs.
Use logLevel to filter by severity (VERBOSE, DEBUG, INFO, WARN, ERROR, FATAL).`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'Package name of the application to filter logs (e.g., "com.example.myapp")',
      },
      lines: {
        type: 'number',
        description: 'Number of recent log lines to retrieve per category (default: 200)',
        default: 200,
      },
      logLevel: {
        type: 'string',
        description: 'Minimum log level: VERBOSE, DEBUG, INFO, WARN, ERROR, FATAL (default: DEBUG)',
        enum: ['VERBOSE', 'DEBUG', 'INFO', 'WARN', 'ERROR', 'FATAL'],
        default: 'DEBUG',
      },
      includeJava: {
        type: 'boolean',
        description: 'Include Java/Kotlin application logs (default: true)',
        default: true,
      },
      includeWebView: {
        type: 'boolean',
        description: 'Include WebView/React Native JavaScript console logs (default: true)',
        default: true,
      },
      includeNative: {
        type: 'boolean',
        description: 'Include native C/C++ code logs (NDK, libc, art) (default: true)',
        default: true,
      },
      includeSystem: {
        type: 'boolean',
        description:
          'Include system logs related to the app (ActivityManager, etc.) (default: true)',
        default: true,
      },
      includeCrashes: {
        type: 'boolean',
        description: 'Include crash logs and stack traces (default: true)',
        default: true,
      },
      since: {
        type: 'string',
        description:
          'Get logs since this timestamp (format: "MM-DD HH:MM:SS.mmm" or relative like "1h", "30m", "5s"). Passed as -T flag to logcat.',
      },
      sinceLastCall: {
        type: 'boolean',
        description:
          'When true, only return logs since the last call to adb_app_logs for this package. Useful for incremental log polling.',
      },
      clear: {
        type: 'boolean',
        description: 'Clear logcat buffer before reading (useful for fresh logs)',
        default: false,
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeAppLogs}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeAppLogs(args as unknown as AppLogsArgs);
  }

  /**
   * Retrieves comprehensive categorized application logs from the connected device.
   * Fetches logcat output, filters by PID/level, categorizes into Java/WebView/native/system/crashes.
   * @param args - Typed app logs arguments.
   * @returns `{ success, packageName, summary, ... }` on success, `{ success: false, error }` on failure.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: logcat fetch with PID filtering, level filtering, and multi-category categorization
  async executeAppLogs(args: AppLogsArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    const options = {
      packageName: args.packageName,
      lines: args.lines ?? 200,
      logLevel: args.logLevel ?? 'DEBUG',
      includeJava: args.includeJava ?? true,
      includeWebView: args.includeWebView ?? true,
      includeNative: args.includeNative ?? true,
      includeSystem: args.includeSystem ?? true,
      includeCrashes: args.includeCrashes ?? true,
      since: args.since,
      sinceLastCall: args.sinceLastCall ?? false,
      clear: args.clear ?? false,
    };

    try {
      // Clear logcat buffer if requested
      if (options.clear) {
        await adb.logcat({ clear: true });
      }

      // Build the logcat command with appropriate filters
      let pid: string | undefined;

      // Get PID if package name is specified
      if (options.packageName) {
        const pidResult = await adb.shell(`pidof ${options.packageName}`);
        if (pidResult.success && pidResult.output) {
          pid = pidResult.output.trim().split(WHITESPACE_SPLIT_RE)[0];
        }
      }

      // Resolve since timestamp
      let sinceTimestamp: string | undefined;
      if (options.sinceLastCall && options.packageName) {
        sinceTimestamp = lastCallTimestamps.get(options.packageName);
      } else if (options.since) {
        sinceTimestamp = resolveSinceTimestamp(options.since);
      }
      // Record current time BEFORE fetching so next sinceLastCall call gets everything
      if (options.sinceLastCall && options.packageName) {
        lastCallTimestamps.set(options.packageName, nowLogcatTimestamp());
      }

      // Get logs — use shell directly to support -T (since) flag
      const fetchLines = options.lines * 3; // Fetch more to ensure we have enough after filtering
      let logcatCmd = `logcat -d -v threadtime -t ${fetchLines}`;
      if (sinceTimestamp) {
        // -T accepts both count and timestamp; quote the timestamp
        logcatCmd = `logcat -d -v threadtime -T '${sinceTimestamp}'`;
      }
      const result = await adb.shell(logcatCmd);

      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Failed to retrieve logs',
        };
      }

      const rawLines = result.output?.split('\n') || [];
      const allEntries: LogEntry[] = [];

      // Parse all log lines
      for (const line of rawLines) {
        const entry = parseLogLine(line);
        if (entry) {
          // Filter by PID if we have one — only include non-app entries that explicitly mention
          // our package name. Never include entries from other PIDs based solely on CRASH_INDICATORS,
          // as that leads to false positives from unrelated system crashes.
          if (pid && entry.pid !== pid) {
            if (options.packageName && entry.message.includes(options.packageName)) {
              allEntries.push(entry);
            }
            continue;
          }
          allEntries.push(entry);
        }
      }

      // Filter by log level
      const minLevelChar = LEVEL_MAP[options.logLevel] || 'D';
      const filteredEntries = filterByLevel(allEntries, minLevelChar);

      // Categorize logs
      const categorized: CategorizedLogs = {
        java: [],
        webview: [],
        native: [],
        system: [],
        crashes: [],
        other: [],
      };

      for (const entry of filteredEntries) {
        const category = categorizeLog(entry, options.packageName);
        categorized[category].push(entry);
      }

      // Limit entries per category
      const limit = options.lines;
      for (const key of Object.keys(categorized) as (keyof CategorizedLogs)[]) {
        categorized[key] = categorized[key].slice(-limit);
      }

      // Build response based on include flags
      const response: Record<string, unknown> = {
        success: true,
        packageName: options.packageName,
        serial: args.serial,
        pid: pid,
        logLevel: options.logLevel,
        meta: {
          rawLineCount: rawLines.length,
          parsedLineCount: allEntries.length,
          filteredByPid: !!pid,
          bufferDescription: sinceTimestamp
            ? `logcat since ${sinceTimestamp}`
            : `last ${fetchLines} lines`,
          ...(sinceTimestamp ? { sinceTimestamp } : {}),
        },
        summary: {
          totalLogs: filteredEntries.length,
          javaLogs: categorized.java.length,
          webviewLogs: categorized.webview.length,
          nativeLogs: categorized.native.length,
          systemLogs: categorized.system.length,
          crashLogs: categorized.crashes.length,
        },
      };

      // Always include crashes if present (critical information)
      if (options.includeCrashes && categorized.crashes.length > 0) {
        response.crashes = {
          description: 'Crash logs and stack traces (FATAL EXCEPTIONS, ANR, native crashes)',
          count: categorized.crashes.length,
          logs: categorized.crashes.map((e) => e.raw),
        };
      }

      if (options.includeJava) {
        response.javaLogs = {
          description: 'Java/Kotlin application logs (Log.d, Log.e, Log.i, etc.)',
          count: categorized.java.length,
          logs: categorized.java.map((e) => e.raw),
        };
      }

      if (options.includeWebView) {
        response.webviewLogs = {
          description: 'WebView, React Native, Cordova, Capacitor JavaScript console logs',
          count: categorized.webview.length,
          logs: categorized.webview.map((e) => e.raw),
          ...(categorized.webview.length === 0
            ? {
                hint: 'No WebView/JavaScript logs found via logcat. For React Native, Cordova, Capacitor, or any app that uses a WebView, console.log() output is only accessible via pw_getConsoleLog. Run "ui_webview connect" first (with webContentsDebuggingEnabled=true in the app), then use "ui_webview getConsoleLog" or "pw_getConsoleLog" to read JS console output.',
              }
            : {}),
        };
      }

      if (options.includeNative) {
        response.nativeLogs = {
          description: 'Native C/C++ code logs (NDK, JNI, libc, art runtime)',
          count: categorized.native.length,
          logs: categorized.native.map((e) => e.raw),
        };
      }

      if (options.includeSystem) {
        response.systemLogs = {
          description: 'System logs (ActivityManager, PackageManager, Process)',
          count: categorized.system.length,
          logs: categorized.system.map((e) => e.raw),
        };
      }

      return response;
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to retrieve application logs',
      };
    }
  }
}
