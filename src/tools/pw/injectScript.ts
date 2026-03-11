/**
 * MCP Tool: pw_injectScript
 * Inject and execute arbitrary JavaScript in the connected WebView via Chrome DevTools Protocol.
 */

import { PlaywrightController } from '../../playwright/controller.js';

const controller = PlaywrightController.getInstance();

export const pwInjectScriptTool = {
  name: 'pw_injectScript',
  description: `Inject and execute JavaScript in the connected WebView via Chrome DevTools Protocol.

The script is evaluated in the page context and supports:
- Accessing DOM: document.querySelector, document.getElementById, etc.
- Reading/modifying page state
- Triggering custom events
- Returning values (use \`return\` at the top level or wrap in an IIFE)

The script is auto-wrapped in an async IIFE so you can use \`await\` directly.
Use \`pw_eval\` for one-liner expressions; use \`pw_injectScript\` for multi-line
scripts that need structured logic.

Examples:
- Check page title: \`return document.title\`
- Get element count: \`return document.querySelectorAll('button').length\`
- Trigger a click: \`document.querySelector('#submit').click(); return true\`
- Await something: \`await new Promise(r => setTimeout(r, 100)); return window.myState\``,
  inputSchema: {
    type: 'object' as const,
    properties: {
      script: {
        type: 'string',
        description: 'JavaScript code to execute in the WebView page context. May use await.'
      },
      packageName: {
        type: 'string',
        description: 'Optional package name for explicit WebView selection when multiple WebViews are present'
      }
    },
    required: ['script']
  }
};

export interface PwInjectScriptArgs {
  script: string;
  packageName?: string;
}

function wrapScript(script: string): string {
  const trimmed = script.trim();
  // If it already looks like an IIFE, use as-is
  if (/^\(async\s*(?:function)?\s*\(/.test(trimmed) || /^\(function\s*\(/.test(trimmed)) {
    return trimmed;
  }
  // Wrap in async IIFE so top-level await and return work
  return `(async () => { ${trimmed} })()`;
}

export async function executePwInjectScript(args: PwInjectScriptArgs): Promise<object> {
  try {
    const expression = wrapScript(args.script);
    const response = await controller.request('evaluate', {
      expression,
      packageName: args.packageName
    });
    return { success: true, ...response };
  } catch (error: unknown) {
    return {
      success: false,
      error: error instanceof Error ? error.message : String(error)
    };
  }
}
