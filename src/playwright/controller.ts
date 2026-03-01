import { executeWebview } from '../tools/ui/webview.js';
import { PLAYWRIGHT_WEBVIEW_PAYLOAD, PLAYWRIGHT_WEBVIEW_PAYLOAD_VERSION } from './payload.js';

export interface PlaywrightRpcResponse {
  jsonrpc: '2.0';
  id: number;
  result?: unknown;
  error?: { message: string };
}

export class PlaywrightController {
  private static instance: PlaywrightController | null = null;
  private lastId = 0;
  private injected = false;

  static getInstance(): PlaywrightController {
    if (!PlaywrightController.instance) {
      PlaywrightController.instance = new PlaywrightController();
    }
    return PlaywrightController.instance;
  }

  private async evaluate(script: string): Promise<unknown> {
    const result = await executeWebview({ command: 'evaluate', script });
    if (!result || (result as { success?: boolean }).success === false) {
      const error = (result as { error?: string }).error || 'WebView evaluation failed';
      throw new Error(error);
    }
    return (result as { result?: unknown }).result;
  }

  async ensureInjected(): Promise<void> {
    const checkScript = `(() => Boolean(window.__MCP_PW_RPC && window.__MCP_PW_RPC.version === '${PLAYWRIGHT_WEBVIEW_PAYLOAD_VERSION}'))()`;
    const injected = await this.evaluate(checkScript);
    if (injected === true) {
      this.injected = true;
      return;
    }
    await this.evaluate(PLAYWRIGHT_WEBVIEW_PAYLOAD);
    this.injected = true;
  }

  private async postRequest(id: number, method: string, params: Record<string, unknown>): Promise<void> {
    const payload = JSON.stringify({ jsonrpc: '2.0', id, method, params });
    const script = `(() => { if (!window.__MCP_PW_RPC) { throw new Error('RPC not initialized'); } window.__MCP_PW_RPC.handleRequest(${payload}); return true; })()`;
    await this.evaluate(script);
  }

  private async getResponse(id: number): Promise<PlaywrightRpcResponse | null> {
    const script = `(() => { if (!window.__MCP_PW_RPC) { return null; } return window.__MCP_PW_RPC.getResponse(${id}); })()`;
    const response = await this.evaluate(script);
    return response as PlaywrightRpcResponse | null;
  }

  private async waitForResponse(id: number, timeoutMs: number): Promise<PlaywrightRpcResponse> {
    const start = Date.now();
    while (Date.now() - start < timeoutMs) {
      const response = await this.getResponse(id);
      if (response) {
        return response;
      }
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    throw new Error('Playwright RPC timeout');
  }

  async request(method: string, params: Record<string, unknown>, timeoutMs = 30000): Promise<PlaywrightRpcResponse> {
    await this.ensureInjected();
    const id = ++this.lastId;
    await this.postRequest(id, method, params);
    return this.waitForResponse(id, timeoutMs);
  }
}
