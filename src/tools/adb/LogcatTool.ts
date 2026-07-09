/**
 * MCP Tool: adb_logcat
 * View Android device logs
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const LOGCAT_TIMESTAMP_RE = /^(\d{2})-(\d{2})\s+(\d{2}):(\d{2}):(\d{2})\.(\d{3})/;
const VALID_FILTER_TOKEN_RE = /^[A-Za-z0-9_.*]+:[VDIWEFSvdiwefs]$/;
const WHITESPACE_SPLIT_RE = /\s+/;

export interface LogcatArgs {
  /** Number of recent log lines to retrieve (default: 100). */
  lines?: number;
  /** Alias for lines: maximum number of recent log lines to retrieve. */
  maxLines?: number;
  /** Logcat filter spec (e.g. "*:E" for errors only). */
  filter?: string;
  /** Only include logs newer than now - sinceMs (best-effort, based on logcat timestamp). */
  sinceMs?: number;
  /** Additional substring filter applied after fetching logcat output. */
  grep?: string;
  /** Package name of the app to filter logs for (e.g. "com.example.app"). */
  packageName?: string;
  /** When true with packageName, filter exclusively by the app's PID. Default: false. */
  strict?: boolean;
  /** Clear the logcat buffer instead of reading. Default: false. */
  clear?: boolean;
  /** Optional device serial to target when multiple Android devices are connected. */
  serial?: string;
}

/**
 * Applies post-fetch filters (grep, sinceMs, line limit) to raw logcat output.
 * @param rawOutput - The raw logcat output string from the device.
 * @param args - Typed logcat arguments containing filter parameters.
 * @returns `{ lines, dropped }` — filtered lines and count of dropped lines.
 */
function applyPostFilters(
  rawOutput: string | undefined,
  args: LogcatArgs,
): { lines: string[]; dropped: number } {
  const sourceLines = String(rawOutput || '')
    .split('\n')
    .filter((line) => line.length > 0);
  let filtered = sourceLines;

  if (args.grep) {
    const needle = args.grep.toLowerCase();
    filtered = filtered.filter((line) => line.toLowerCase().includes(needle));
  }

  if (typeof args.sinceMs === 'number' && Number.isFinite(args.sinceMs) && args.sinceMs > 0) {
    const threshold = Date.now() - args.sinceMs;
    // logcat -v time: "MM-DD HH:MM:SS.mmm ..."
    const now = new Date();
    // Parse logcat timestamp prefix and compare against the threshold
    filtered = filtered.filter((line) => {
      const m = line.match(LOGCAT_TIMESTAMP_RE);
      if (!m) return true; // keep unknown format lines
      const month = Number(m[1]) - 1;
      const day = Number(m[2]);
      const hh = Number(m[3]);
      const mm = Number(m[4]);
      const ss = Number(m[5]);
      const ms = Number(m[6]);
      const ts = new Date(now.getFullYear(), month, day, hh, mm, ss, ms).getTime();
      return ts >= threshold;
    });
  }

  const requestedMax = args.maxLines ?? args.lines;
  if (typeof requestedMax === 'number' && requestedMax > 0 && filtered.length > requestedMax) {
    const dropped = filtered.length - requestedMax;
    return { lines: filtered.slice(-requestedMax), dropped };
  }

  return { lines: filtered, dropped: sourceLines.length - filtered.length };
}

/**
 * Implements the `adb_logcat` MCP tool.
 * Views logs from the connected Android device with filtering by level, package, and time.
 */
export class LogcatTool implements McpTool {
  readonly name = 'adb_logcat';
  readonly description = `View logs from the connected Android device.

Filter examples:
- *:E - Only errors
- *:W - Warnings and above
- ActivityManager:I *:S - Only ActivityManager at Info level
- MyApp:D *:S - Only logs from MyApp at Debug level

Use packageName + strict:true to see ONLY logs from a specific app process (filtered by PID).`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      lines: {
        type: 'number',
        description: 'Number of recent log lines to retrieve (default: 100)',
        default: 100,
      },
      maxLines: {
        type: 'number',
        description: 'Alias for lines: maximum number of recent log lines to retrieve',
      },
      filter: {
        type: 'string',
        description: 'Logcat filter spec (e.g., "*:E" for errors only)',
      },
      sinceMs: {
        type: 'number',
        description:
          'Only include logs newer than now - sinceMs (best-effort, based on logcat timestamp prefix).',
      },
      grep: {
        type: 'string',
        description: 'Additional substring filter applied after fetching logcat output.',
      },
      packageName: {
        type: 'string',
        description:
          'Package name of the app to filter logs for (e.g., "com.example.app"). When provided with strict:true, only logs from the app\'s PID are returned.',
      },
      strict: {
        type: 'boolean',
        description:
          "When true and packageName is provided, filter logcat output exclusively by the app's PID. No logs from other processes will be included. (default: false)",
        default: false,
      },
      clear: {
        type: 'boolean',
        description: 'Clear the logcat buffer instead of reading',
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
   * MCP entry point — delegates to {@link executeLogcat}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeLogcat(args as unknown as LogcatArgs);
  }

  /**
   * Retrieves or clears logcat output from the connected device.
   * Supports strict PID filtering, grep, sinceMs time filtering, and line limits.
   * @param args - Typed logcat arguments.
   * @returns `{ success, output, lines, ... }` on success, `{ success: false, error }` on failure.
   */
  async executeLogcat(args: LogcatArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      if (args.clear) {
        await adb.logcat({ clear: true });
        return {
          success: true,
          message: 'Logcat buffer cleared',
        };
      }

      const lineLimit = args.maxLines ?? args.lines ?? 100;

      // Validate and normalise the filter string.
      // Valid logcat filter tokens are:  TAG:LEVEL  or  *:LEVEL
      // where LEVEL ∈ {V, D, I, W, E, F, S} (case-insensitive).
      const _VALID_FILTER_TOKEN = VALID_FILTER_TOKEN_RE;
      let filterHint: string | undefined;

      const buildFilter = (f: string | undefined): string => {
        if (!f) return '';

        // Warn when a bare token (no ":LEVEL") is present — likely a mistake.
        const tokens = f.trim().split(WHITESPACE_SPLIT_RE);
        const bareTokens = tokens.filter((t) => !t.includes(':'));
        if (bareTokens.length > 0) {
          filterHint =
            `Filter token(s) without a log level: ${bareTokens.join(', ')}. ` +
            'Expected format is TAG:LEVEL (e.g. "MyApp:D"). ' +
            'Bare tokens are passed through but may not filter as expected.';
        }

        const effective = (f.includes('*:') ? f : `${f} *:S`).trim();
        return ` ${effective}`;
      };

      // Strict PID filtering: resolve the app's PID and use --pid= logcat flag
      if (args.strict && args.packageName) {
        const pidResult = await adb.shell(`pidof ${args.packageName}`);
        if (!pidResult.success || !pidResult.output?.trim()) {
          return {
            success: false,
            error: `Could not resolve PID for package '${args.packageName}'. Is the app running?`,
            packageName: args.packageName,
            serial: args.serial,
          };
        }
        const pid = pidResult.output.trim().split(WHITESPACE_SPLIT_RE)[0];
        const filterPart = buildFilter(args.filter);
        const result = await adb.shell(`logcat -d -t ${lineLimit} --pid=${pid}${filterPart}`);
        const post = applyPostFilters(result.output, args);
        return {
          success: result.success,
          output: post.lines.join('\n'),
          lines: post.lines,
          dropped: post.dropped,
          error: result.error,
          lineCount: post.lines.length,
          packageName: args.packageName,
          pid,
          serial: args.serial,
          ...(filterHint ? { filterHint } : {}),
        };
      }

      const result = await adb.logcat({
        lines: lineLimit,
        filter: args.filter
          ? args.filter.includes('*:')
            ? args.filter
            : `${args.filter} *:S`
          : undefined,
      });
      const post = applyPostFilters(result.output, args);

      return {
        success: result.success,
        output: post.lines.join('\n'),
        lines: post.lines,
        dropped: post.dropped,
        error: result.error,
        lineCount: post.lines.length,
        serial: args.serial,
        ...(filterHint ? { filterHint } : {}),
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Logcat failed',
      };
    }
  }
}
