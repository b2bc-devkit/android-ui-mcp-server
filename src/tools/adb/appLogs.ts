/**
 * MCP Tool: adb_app_logs
 * Retrieve comprehensive application logs including ADB, Java, WebView/React, and native C code
 */

import { getAdbClient } from '../../adb/adbClient.js';

export const appLogsTool = {
  name: 'adb_app_logs',
  description: `Get comprehensive logs from an Android application.

This tool retrieves logs from multiple sources:
- **Java/Kotlin code**: Application logs from Java/Kotlin code (Log.d, Log.e, etc.)
- **WebView/React**: JavaScript console logs from WebViews and React Native
- **Native/C code**: NDK and native library logs (libc, art, DEBUG)
- **System**: General system logs related to the app

Filter by package name to focus on a specific application's logs.
Use logLevel to filter by severity (VERBOSE, DEBUG, INFO, WARN, ERROR, FATAL).`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'Package name of the application to filter logs (e.g., "com.example.myapp")'
      },
      lines: {
        type: 'number',
        description: 'Number of recent log lines to retrieve per category (default: 200)',
        default: 200
      },
      logLevel: {
        type: 'string',
        description: 'Minimum log level: VERBOSE, DEBUG, INFO, WARN, ERROR, FATAL (default: DEBUG)',
        enum: ['VERBOSE', 'DEBUG', 'INFO', 'WARN', 'ERROR', 'FATAL'],
        default: 'DEBUG'
      },
      includeJava: {
        type: 'boolean',
        description: 'Include Java/Kotlin application logs (default: true)',
        default: true
      },
      includeWebView: {
        type: 'boolean',
        description: 'Include WebView/React Native JavaScript console logs (default: true)',
        default: true
      },
      includeNative: {
        type: 'boolean',
        description: 'Include native C/C++ code logs (NDK, libc, art) (default: true)',
        default: true
      },
      includeSystem: {
        type: 'boolean',
        description: 'Include system logs related to the app (ActivityManager, etc.) (default: true)',
        default: true
      },
      includeCrashes: {
        type: 'boolean',
        description: 'Include crash logs and stack traces (default: true)',
        default: true
      },
      since: {
        type: 'string',
        description: 'Get logs since timestamp (format: "MM-DD HH:MM:SS.mmm" or relative like "1h", "30m", "5s")'
      },
      clear: {
        type: 'boolean',
        description: 'Clear logcat buffer before reading (useful for fresh logs)',
        default: false
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: []
  }
};

export interface AppLogsArgs {
  serial?: string;
  packageName?: string;
  lines?: number;
  logLevel?: 'VERBOSE' | 'DEBUG' | 'INFO' | 'WARN' | 'ERROR' | 'FATAL';
  includeJava?: boolean;
  includeWebView?: boolean;
  includeNative?: boolean;
  includeSystem?: boolean;
  includeCrashes?: boolean;
  since?: string;
  clear?: boolean;
}

interface LogEntry {
  timestamp: string;
  pid: string;
  tid: string;
  level: string;
  tag: string;
  message: string;
  raw: string;
}

interface CategorizedLogs {
  java: LogEntry[];
  webview: LogEntry[];
  native: LogEntry[];
  system: LogEntry[];
  crashes: LogEntry[];
  other: LogEntry[];
}

// Log level priority mapping
const LOG_LEVELS: Record<string, number> = {
  'V': 1, // VERBOSE
  'D': 2, // DEBUG
  'I': 3, // INFO
  'W': 4, // WARN
  'E': 5, // ERROR
  'F': 6, // FATAL
  'A': 6, // ASSERT (same as FATAL)
};

const LEVEL_MAP: Record<string, string> = {
  'VERBOSE': 'V',
  'DEBUG': 'D',
  'INFO': 'I',
  'WARN': 'W',
  'ERROR': 'E',
  'FATAL': 'F',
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

function parseLogLine(line: string): LogEntry | null {
  // Standard logcat format: MM-DD HH:MM:SS.mmm PID TID LEVEL TAG: MESSAGE
  // Or: DATE TIME PID TID LEVEL TAG: MESSAGE
  const match = line.match(/^(\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2}\.\d{3})\s+(\d+)\s+(\d+)\s+([VDIWEFA])\s+([^:]+):\s*(.*)$/);
  
  if (match) {
    return {
      timestamp: match[1],
      pid: match[2],
      tid: match[3],
      level: match[4],
      tag: match[5].trim(),
      message: match[6],
      raw: line
    };
  }
  
  // Try alternative format without timestamp
  const altMatch = line.match(/^([VDIWEFA])\/([^(]+)\((\s*\d+)\):\s*(.*)$/);
  if (altMatch) {
    return {
      timestamp: '',
      pid: altMatch[3].trim(),
      tid: '',
      level: altMatch[1],
      tag: altMatch[2].trim(),
      message: altMatch[4],
      raw: line
    };
  }
  
  return null;
}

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

function filterByLevel(entries: LogEntry[], minLevel: string): LogEntry[] {
  const minPriority = LOG_LEVELS[minLevel] || 2;
  return entries.filter(entry => (LOG_LEVELS[entry.level] || 0) >= minPriority);
}

export async function executeAppLogs(args: AppLogsArgs): Promise<object> {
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
        pid = pidResult.output.trim().split(/\s+/)[0];
      }
    }
    
    // Get logs - we'll fetch more lines and filter client-side for better categorization
    const fetchLines = options.lines * 3; // Fetch more to ensure we have enough after filtering
    const result = await adb.logcat({ lines: fetchLines });
    
    if (!result.success) {
      return {
        success: false,
        error: result.error || 'Failed to retrieve logs'
      };
    }
    
    const rawLines = result.output?.split('\n') || [];
    const allEntries: LogEntry[] = [];
    
    // Parse all log lines
    for (const line of rawLines) {
      const entry = parseLogLine(line);
      if (entry) {
        // Filter by PID if we have one
        if (pid && entry.pid !== pid) {
          // Still include crash logs and system logs mentioning our package
          if (options.packageName && 
              (entry.message.includes(options.packageName) || 
               CRASH_INDICATORS.some(i => entry.raw.includes(i)))) {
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
      other: []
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
      summary: {
        totalLogs: filteredEntries.length,
        javaLogs: categorized.java.length,
        webviewLogs: categorized.webview.length,
        nativeLogs: categorized.native.length,
        systemLogs: categorized.system.length,
        crashLogs: categorized.crashes.length,
      }
    };
    
    // Always include crashes if present (critical information)
    if (options.includeCrashes && categorized.crashes.length > 0) {
      response.crashes = {
        description: 'Crash logs and stack traces (FATAL EXCEPTIONS, ANR, native crashes)',
        count: categorized.crashes.length,
        logs: categorized.crashes.map(e => e.raw)
      };
    }
    
    if (options.includeJava) {
      response.javaLogs = {
        description: 'Java/Kotlin application logs (Log.d, Log.e, Log.i, etc.)',
        count: categorized.java.length,
        logs: categorized.java.map(e => e.raw)
      };
    }
    
    if (options.includeWebView) {
      response.webviewLogs = {
        description: 'WebView, React Native, Cordova, Capacitor JavaScript console logs',
        count: categorized.webview.length,
        logs: categorized.webview.map(e => e.raw)
      };
    }
    
    if (options.includeNative) {
      response.nativeLogs = {
        description: 'Native C/C++ code logs (NDK, JNI, libc, art runtime)',
        count: categorized.native.length,
        logs: categorized.native.map(e => e.raw)
      };
    }
    
    if (options.includeSystem) {
      response.systemLogs = {
        description: 'System logs (ActivityManager, PackageManager, Process)',
        count: categorized.system.length,
        logs: categorized.system.map(e => e.raw)
      };
    }
    
    return response;
    
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Failed to retrieve application logs'
    };
  }
}
