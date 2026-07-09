/**
 * MCP Tool: adb_broadcastIntent
 * Send an Android broadcast intent via "adb shell am broadcast".
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const INTENT_FAILURE_RE = /exception|error|failure/i;

export interface BroadcastIntentArgs {
  /** Broadcast intent action, e.g. "android.intent.action.BATTERY_LOW". */
  action: string;
  /** Optional target package name to restrict the broadcast receiver. */
  packageName?: string;
  /** Optional explicit component "package/class" to target a specific receiver. */
  component?: string;
  /** Key-value extras: strings → --es, integers → --ei, booleans → --ez, floats → --ef. */
  extras?: Record<string, unknown>;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `adb_broadcastIntent` MCP tool.
 * Sends an Android broadcast intent via "adb shell am broadcast".
 */
export class BroadcastIntentTool implements McpTool {
  readonly name = 'adb_broadcastIntent';
  readonly description = `Send an Android broadcast intent via "adb shell am broadcast".

Useful for:
- Triggering app background events
- Simulating system broadcasts (e.g. battery, network change)
- Communicating with BroadcastReceivers for testing
- Automating app flows that respond to intents

Examples:
- Simulate battery low: action=android.intent.action.BATTERY_LOW
- Send custom broadcast: action=com.example.MY_ACTION, packageName=com.example.app, extras={key:"value"}`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      action: {
        type: 'string',
        description: 'Broadcast intent action, e.g. "android.intent.action.BATTERY_LOW"',
      },
      packageName: {
        type: 'string',
        description: 'Optional target package name to restrict the broadcast receiver',
      },
      component: {
        type: 'string',
        description: 'Optional explicit component "package/class" to target a specific receiver',
      },
      extras: {
        type: 'object',
        description:
          'Key-value extras. Strings → --es, integers → --ei, booleans → --ez, floats → --ef',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected',
      },
    },
    required: ['action'],
  };

  /**
   * MCP entry point — delegates to {@link executeBroadcastIntent}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeBroadcastIntent(args as unknown as BroadcastIntentArgs);
  }

  /**
   * Sends a broadcast intent on the connected device.
   * Builds the `am broadcast` command with action, component/package, and typed extras.
   * @param args - Typed broadcast intent arguments.
   * @returns `{ success, output, command }` on success, `{ success: false, error }` on failure.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: am broadcast builder with typed extras (boolean/int/float/string)
  async executeBroadcastIntent(args: BroadcastIntentArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    if (!args.action?.trim()) {
      return { success: false, error: 'action is required' };
    }

    const parts: string[] = ['am', 'broadcast', '-a', args.action.trim()];

    // Explicit component takes priority over package-scoped broadcast
    if (args.component) {
      parts.push('-n', args.component);
    } else if (args.packageName) {
      parts.push('-p', args.packageName);
    }

    if (args.extras) {
      for (const [key, value] of Object.entries(args.extras)) {
        // Shell-quote helper for string values containing spaces
        const shellQuote = (s: string) => `'${s.replace(/'/g, "'\\''")}' `;
        // Map JS types to am broadcast extra flags (--ez, --ei, --ef, --es)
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
      const failed = INTENT_FAILURE_RE.test(output);

      return {
        success: !failed,
        output,
        command: parts.join(' '),
        ...(failed ? { error: output } : { message: 'Broadcast sent' }),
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
