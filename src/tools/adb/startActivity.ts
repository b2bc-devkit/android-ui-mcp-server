/**
 * MCP Tools: adb_startActivity / adb_broadcastIntent
 * Launch activities and send broadcast intents via ADB.
 */

import { getAdbClient } from '../../adb/adbClient.js';

// ---------------------------------------------------------------------------
// adb_startActivity
// ---------------------------------------------------------------------------

export const startActivityTool = {
  name: 'adb_startActivity',
  description: `Start an Android Activity via "adb shell am start".

Supports explicit (component) and implicit (action/data) intents.

Examples:
- Open a specific activity: packageName=com.example.app, activity=.MainActivity
- Open a URL: action=android.intent.action.VIEW, data=https://example.com
- Open app settings: action=android.settings.APPLICATION_DETAILS_SETTINGS, data=package:com.example.app
- Pass extras: extras={myKey: "myValue", count: 42}

Result includes the am start output so you can see if the activity was not found or was already running.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'App package name, e.g. "com.example.myapp". Required unless action is set.'
      },
      activity: {
        type: 'string',
        description: 'Activity class name, e.g. ".MainActivity" or "com.example.app.MainActivity". Combined with packageName to form the component.'
      },
      component: {
        type: 'string',
        description: 'Explicit component name, e.g. "com.example.app/.MainActivity" or "com.example.app/com.example.app.MainActivity". Use this instead of packageName+activity when you already have the full component path.'
      },
      action: {
        type: 'string',
        description: 'Intent action, e.g. "android.intent.action.VIEW". Use alone or alongside packageName/activity.'
      },
      data: {
        type: 'string',
        description: 'Intent data URI, e.g. "https://example.com" or "package:com.example.app".'
      },
      extras: {
        type: 'object',
        description: 'Key-value pairs to pass as string extras (--es key value). Numbers are passed as --ei, booleans as --ez.'
      },
      flags: {
        type: 'string',
        description: 'Intent flags as hex, e.g. "0x10000000" (FLAG_ACTIVITY_NEW_TASK).'
      },
      waitForLaunch: {
        type: 'boolean',
        description: 'If true, include -W flag so the command waits until the activity has fully launched (default: false).'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected.'
      }
    },
    required: []
  }
};

export interface StartActivityArgs {
  packageName?: string;
  activity?: string;
  component?: string;
  action?: string;
  data?: string;
  extras?: Record<string, unknown>;
  flags?: string;
  waitForLaunch?: boolean;
  serial?: string;
}

export async function executeStartActivity(args: StartActivityArgs): Promise<object> {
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
      `cmd package resolve-activity --brief ${args.packageName} | tail -1`
    );
    const component = (result.output || '').trim();
    if (component && component.includes('/')) {
      parts.push(component);
    } else {
      // Fallback: monkey launch
      const monkeyResult = await adb.shell(
        `monkey -p ${args.packageName} -c android.intent.category.LAUNCHER 1`
      );
      const monkeyOutput = (monkeyResult.output || '').trim();
      const monkeySuccess = monkeyResult.success && monkeyOutput.includes('Events injected: 1');
      return {
        success: monkeySuccess,
        method: 'monkey-launch',
        output: monkeyOutput,
        ...(monkeySuccess ? {} : {
          error: `Failed to launch '${args.packageName}'. The app may not be installed.`,
          hint: `Run adb_shell with "pm list packages | grep ${args.packageName}" to verify.`
        })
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
      const shellQuote = (s: string) => `'${s.replace(/'/g, "'\\''")}'\ `;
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
    const failed = /error|exception|does not exist|no activity|unable to find|not found|warning: activity not started/i.test(output);

    return {
      success: !failed,
      output,
      command: parts.join(' '),
      ...(failed ? { error: output } : { message: 'Activity started' })
    };
  } catch (error) {
    return {
      success: false,
      error: error instanceof Error ? error.message : String(error)
    };
  }
}

// ---------------------------------------------------------------------------
// adb_broadcastIntent
// ---------------------------------------------------------------------------

export const broadcastIntentTool = {
  name: 'adb_broadcastIntent',
  description: `Send an Android broadcast intent via "adb shell am broadcast".

Useful for:
- Triggering app background events
- Simulating system broadcasts (e.g. battery, network change)
- Communicating with BroadcastReceivers for testing
- Automating app flows that respond to intents

Examples:
- Simulate battery low: action=android.intent.action.BATTERY_LOW
- Send custom broadcast: action=com.example.MY_ACTION, packageName=com.example.app, extras={key:"value"}`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      action: {
        type: 'string',
        description: 'Broadcast intent action, e.g. "android.intent.action.BATTERY_LOW"'
      },
      packageName: {
        type: 'string',
        description: 'Optional target package name to restrict the broadcast receiver'
      },
      component: {
        type: 'string',
        description: 'Optional explicit component "package/class" to target a specific receiver'
      },
      extras: {
        type: 'object',
        description: 'Key-value extras. Strings → --es, integers → --ei, booleans → --ez, floats → --ef'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected'
      }
    },
    required: ['action']
  }
};

export interface BroadcastIntentArgs {
  action: string;
  packageName?: string;
  component?: string;
  extras?: Record<string, unknown>;
  serial?: string;
}

export async function executeBroadcastIntent(args: BroadcastIntentArgs): Promise<object> {
  const adb = getAdbClient(args.serial);

  if (!args.action?.trim()) {
    return { success: false, error: 'action is required' };
  }

  const parts: string[] = ['am', 'broadcast', '-a', args.action.trim()];

  if (args.component) {
    parts.push('-n', args.component);
  } else if (args.packageName) {
    parts.push('-p', args.packageName);
  }

  if (args.extras) {
    for (const [key, value] of Object.entries(args.extras)) {
      const shellQuote = (s: string) => `'${s.replace(/'/g, "'\\''")}'\ `;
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
    const failed = /exception|error|failure/i.test(output);

    return {
      success: !failed,
      output,
      command: parts.join(' '),
      ...(failed ? { error: output } : { message: 'Broadcast sent' })
    };
  } catch (error) {
    return {
      success: false,
      error: error instanceof Error ? error.message : String(error)
    };
  }
}
