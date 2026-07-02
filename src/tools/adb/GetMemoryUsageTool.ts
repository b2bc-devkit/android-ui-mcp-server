/**
 * MCP Tool: adb_getMemoryUsage
 * Get memory usage statistics for an Android app.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

export interface GetMemoryUsageArgs {
  /** App package name, e.g. "com.example.myapp". */
  packageName: string;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Parses a kilobyte value from output text using a regex pattern.
 * @param output - The raw dumpsys meminfo output string.
 * @param pattern - Regex with one capture group containing the numeric value.
 * @returns The parsed number in KB, or undefined if not found.
 */
function parseKb(output: string, pattern: RegExp): number | undefined {
  const m = output.match(pattern);
  if (!m) return undefined;
  const num = parseInt(m[1].replace(/,/g, ''), 10);
  return isNaN(num) ? undefined : num;
}

/**
 * Implements the `adb_getMemoryUsage` MCP tool.
 * Retrieves memory usage statistics for an Android app via dumpsys meminfo.
 */
export class GetMemoryUsageTool implements McpTool {
  readonly name = 'adb_getMemoryUsage';
  readonly description = `Get memory usage statistics for an Android app.

Returns PSS (Proportional Set Size) breakdown including native heap, Dalvik heap, graphics,
stack, and total memory. All values are in kilobytes.

Uses "adb shell dumpsys meminfo" under the hood.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'App package name, e.g. "com.example.myapp"'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected'
      }
    },
    required: ['packageName']
  };

  /**
   * MCP entry point — delegates to {@link executeGetMemoryUsage}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeGetMemoryUsage(args as unknown as GetMemoryUsageArgs);
  }

  /**
   * Retrieves memory usage statistics for the specified app.
   * Runs dumpsys meminfo and parses PSS breakdown (native heap, Dalvik, graphics, etc.).
   * @param args - Typed get memory usage arguments.
   * @returns `{ success, packageName, memoryKb, ... }` on success, `{ success: false, error }` on failure.
   */
  async executeGetMemoryUsage(args: GetMemoryUsageArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    // Validate package name to prevent injection
    if (!/^[a-zA-Z][a-zA-Z0-9._]*$/.test(args.packageName)) {
      return {
        success: false,
        error: 'Invalid package name format',
        errorCode: 'INVALID_PACKAGE_NAME'
      };
    }

    try {
      const result = await adb.shell(`dumpsys meminfo ${args.packageName}`);

      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Failed to run dumpsys meminfo',
          errorCode: 'SHELL_ERROR'
        };
      }

      const output = result.output || '';

      if (output.includes('No process found') || output.includes('not found')) {
        return {
          success: false,
          error: `No running process found for package: ${args.packageName}`,
          errorCode: 'PROCESS_NOT_FOUND',
          suggestion: 'Make sure the app is running. Launch it first with adb_launchApp.'
        };
      }

      // Parse PSS values (kilobytes)
      const totalPss = parseKb(output, /TOTAL PSS:\s+([\d,]+)/i) ??
        parseKb(output, /TOTAL\s+[\d,]+\s+([\d,]+)/);
      const nativeHeap = parseKb(output, /Native Heap\s+[\d,]+\s+([\d,]+)/i);
      const dalvikHeap = parseKb(output, /Dalvik Heap\s+[\d,]+\s+([\d,]+)/i);
      const dalvikOther = parseKb(output, /Dalvik Other\s+[\d,]+\s+([\d,]+)/i);
      const graphics = parseKb(output, /Gfx dev\s+[\d,]+\s+([\d,]+)/i) ??
        parseKb(output, /EGL.*?\s+[\d,]+\s+([\d,]+)/i);
      const stack = parseKb(output, /Stack\s+[\d,]+\s+([\d,]+)/i);
      const code = parseKb(output, /\.so mmap\s+[\d,]+\s+([\d,]+)/i) ??
        parseKb(output, /jar mmap\s+[\d,]+\s+([\d,]+)/i);
      const javaHeap = parseKb(output, /Java Heap:\s+([\d,]+)/i);
      const nativeHeapSummary = parseKb(output, /Native Heap:\s+([\d,]+)/i);
      const uptime = output.match(/uptime: ([^\n]+)/)?.[1]?.trim();
      const pid = output.match(/\*\* MEMINFO in pid (\d+)/)?.[1];

      return {
        success: true,
        packageName: args.packageName,
        pid: pid ? parseInt(pid, 10) : undefined,
        uptime,
        memoryKb: {
          totalPss,
          nativeHeap: nativeHeap ?? nativeHeapSummary,
          dalvikHeap: dalvikHeap ?? javaHeap,
          dalvikOther,
          graphics,
          stack,
          code
        },
        rawSummary: output.split('\n').slice(0, 30).join('\n')
      };
    } catch (error) {
      return {
        success: false,
        error: error instanceof Error ? error.message : String(error),
        errorCode: 'UNEXPECTED_ERROR'
      };
    }
  }
}
