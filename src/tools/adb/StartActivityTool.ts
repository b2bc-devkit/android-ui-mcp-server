/**
 * MCP Tool: adb_startActivity
 * Start an Android Activity via "adb shell am start".
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const AM_START_FAILURE_RE =
  /error|exception|does not exist|no activity|unable to find|not found|warning: activity not started/i;

export interface StartActivityArgs {
  /** App package name, e.g. "com.example.myapp". Required unless action or component is set. */
  packageName?: string;
  /** Activity class name, e.g. ".MainActivity" or "com.example.app.MainActivity". */
  activity?: string;
  /** Explicit component name, e.g. "com.example.app/.MainActivity". */
  component?: string;
  /** Intent action, e.g. "android.intent.action.VIEW". */
  action?: string;
  /** Intent data URI, e.g. "https://example.com" or "package:com.example.app". */
  data?: string;
  /** Key-value pairs to pass as intent extras (--es, --ei, --ez, --ef). */
  extras?: Record<string, unknown>;
  /** Intent flags as hex, e.g. "0x10000000" (FLAG_ACTIVITY_NEW_TASK). */
  flags?: string;
  /** If true, include -W flag to wait until the activity has fully launched. Default: false. */
  waitForLaunch?: boolean;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `adb_startActivity` MCP tool.
 * Starts an Android Activity via "adb shell am start" with explicit or implicit intents.
 */
export class StartActivityTool implements McpTool {
  readonly name = 'adb_startActivity';
  readonly description = `Start an Android Activity via "adb shell am start".

Supports explicit (component) and implicit (action/data) intents.

Examples:
- Open a specific activity: packageName=com.example.app, activity=.MainActivity
- Open a URL: action=android.intent.action.VIEW, data=https://example.com
- Open app settings: action=android.settings.APPLICATION_DETAILS_SETTINGS, data=package:com.example.app
- Pass extras: extras={myKey: "myValue", count: 42}

Result includes the am start output so you can see if the activity was not found or was already running.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'App package name, e.g. "com.example.myapp". Required unless action is set.',
      },
      activity: {
        type: 'string',
        description:
          'Activity class name, e.g. ".MainActivity" or "com.example.app.MainActivity". Combined with packageName to form the component.',
      },
      component: {
        type: 'string',
        description:
          'Explicit component name, e.g. "com.example.app/.MainActivity" or "com.example.app/com.example.app.MainActivity". Use this instead of packageName+activity when you already have the full component path.',
      },
      action: {
        type: 'string',
        description:
          'Intent action, e.g. "android.intent.action.VIEW". Use alone or alongside packageName/activity.',
      },
      data: {
        type: 'string',
        description: 'Intent data URI, e.g. "https://example.com" or "package:com.example.app".',
      },
      extras: {
        type: 'object',
        description:
          'Key-value pairs to pass as string extras (--es key value). Numbers are passed as --ei, booleans as --ez.',
      },
      flags: {
        type: 'string',
        description: 'Intent flags as hex, e.g. "0x10000000" (FLAG_ACTIVITY_NEW_TASK).',
      },
      waitForLaunch: {
        type: 'boolean',
        description:
          'If true, include -W flag so the command waits until the activity has fully launched (default: false).',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected.',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeStartActivity}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeStartActivity(args as unknown as StartActivityArgs);
  }

  /**
   * Starts an Activity on the connected device via am start.
   * Resolves component from packageName/activity, falls back to monkey launch for main activity.
   * @param args - Typed start activity arguments.
   * @returns `{ success, output, command, ... }` on success, `{ success: false, error }` on failure.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: activity launcher with component resolution, intent flags, and monkey fallback
  async executeStartActivity(args: StartActivityArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    if (!args.packageName && !args.action && !args.component) {
      return { success: false, error: 'Either packageName, action, or component is required' };
    }

    const parts: string[] = ['am', 'start'];

    if (args.waitForLaunch) {
      parts.push('-W');
    }

    if (args.action) {
      parts.push('-a', args.action);
    }

    // component takes priority over packageName+activity construction
    if (args.component) {
      parts.push('-n', args.component);
    } else if (args.packageName && args.activity) {
      const component = args.activity.startsWith('.')
        ? `${args.packageName}/${args.packageName}${args.activity}`
        : `${args.packageName}/${args.activity}`;
      parts.push('-n', component);
    } else if (args.packageName && !args.activity) {
      // Launch default (launcher) activity for the package
      parts.push('-n');
      // Use monkey as fallback for main activity via package arg
      const result = await adb.shell(
        `cmd package resolve-activity --brief ${args.packageName} | tail -1`,
      );
      const component = (result.output || '').trim();
      if (component?.includes('/')) {
        parts.push(component);
      } else {
        // Fallback: monkey launch
        const monkeyResult = await adb.shell(
          `monkey -p ${args.packageName} -c android.intent.category.LAUNCHER 1`,
        );
        const monkeyOutput = (monkeyResult.output || '').trim();
        const monkeySuccess = monkeyResult.success && monkeyOutput.includes('Events injected: 1');
        return {
          success: monkeySuccess,
          method: 'monkey-launch',
          output: monkeyOutput,
          ...(monkeySuccess
            ? {}
            : {
                error: `Failed to launch '${args.packageName}'. The app may not be installed.`,
                hint: `Run adb_shell with "pm list packages | grep ${args.packageName}" to verify.`,
              }),
        };
      }
    }

    if (args.data) {
      parts.push('-d', args.data);
    }

    if (args.flags) {
      parts.push('-f', args.flags);
    }

    if (args.extras) {
      for (const [key, value] of Object.entries(args.extras)) {
        // Shell-quote string values to handle spaces and special characters
        const shellQuote = (s: string) => `'${s.replace(/'/g, "'\\''")}' `;
        if (typeof value === 'boolean') {
          parts.push('--ez', key, String(value));
        } else if (typeof value === 'number' && Number.isInteger(value)) {
          parts.push('--ei', key, String(value));
        } else if (typeof value === 'number') {
          parts.push('--ef', key, String(value));
        } else {
          const strVal = String(value);
          parts.push('--es', key, strVal.includes(' ') ? shellQuote(strVal).trimEnd() : strVal);
        }
      }
    }

    try {
      const result = await adb.shell(parts.join(' '));
      const output = (result.output || '').trim();
      // am start exits 0 even on error — detect failure from output text
      const failed = AM_START_FAILURE_RE.test(output);

      return {
        success: !failed,
        output,
        command: parts.join(' '),
        ...(failed ? { error: output } : { message: 'Activity started' }),
      };
    } catch (error) {
      return {
        success: false,
        // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
        error: error instanceof Error ? error.message : String(error),
      };
    }
  }
}
