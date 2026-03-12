/**
 * MCP Tool: pw_getPageInfo
 * Get current WebView page URL and title via CDP Page.getNavigationHistory.
 * Works even when Content-Security-Policy blocks JavaScript eval.
 */

import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';

export const pwGetPageInfoTool = {
  name: 'pw_getPageInfo',
  description: `Get the current URL and title of the connected WebView page.

Unlike pw_eval, this tool does NOT require JavaScript eval and works even when
Content-Security-Policy (CSP) blocks unsafe-eval. It uses the CDP
Page.getNavigationHistory command, which is a privileged DevTools call.

Also reports cspBlocking, which indicates whether the page is using a CSP that
would prevent pw_* eval-based tools from working.

Useful for:
- Detecting the current URL in a SPA (single-page app) that uses hash or history routing
- Getting the page title without executing JavaScript
- Diagnosing why pw_* tools time out (CSP blocking)`,
  inputSchema: {
    type: 'object' as const,
    properties: {},
    required: []
  }
};

export interface PwGetPageInfoArgs {
  // No parameters needed
}

export async function executePwGetPageInfo(_args: PwGetPageInfoArgs): Promise<object> {
  const bridge = getChromeDevToolsBridge();

  if (!bridge.isConnected()) {
    return {
      success: false,
      error: 'Not connected to any WebView',
      errorCode: 'NOT_CONNECTED',
      hint: 'Connect first via ui_webview connect, then call pw_getPageInfo'
    };
  }

  const info = await bridge.getPageInfo();

  return {
    success: true,
    url: info.url,
    title: info.title,
    cspBlocking: info.cspBlocking,
    ...(info.cspBlocking
      ? {
          cspHint:
            'CSP blocks unsafe-eval in this WebView. All pw_* eval-based tools will timeout. '
            + 'Use ui_webview CDP commands, ui_findElements with webview:true, or relax CSP '
            + 'for debug builds (add unsafe-eval to script-src).'
        }
      : {})
  };
}
