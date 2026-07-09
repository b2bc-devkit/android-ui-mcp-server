import { beforeEach, describe, expect, it, vi } from 'vitest';

const isConnected = vi.fn();
const getPageInfo = vi.fn();

vi.mock('../../../src/webview/chromeDevTools.js', () => ({
  getChromeDevToolsBridge: vi.fn(() => ({ isConnected, getPageInfo })),
}));

const { GetPageInfoTool } = await import('../../../src/tools/pw/GetPageInfoTool.js');
const executePwGetPageInfo = (args: Record<string, unknown>) => new GetPageInfoTool().execute(args);

describe('executePwGetPageInfo', () => {
  beforeEach(() => {
    isConnected.mockReset();
    getPageInfo.mockReset();
  });

  it('returns NOT_CONNECTED when there is no active WebView session', async () => {
    isConnected.mockReturnValue(false);

    const result = (await executePwGetPageInfo({})) as { success: boolean; errorCode: string };

    expect(result.success).toBe(false);
    expect(result.errorCode).toBe('NOT_CONNECTED');
    expect(getPageInfo).not.toHaveBeenCalled();
  });

  it('returns url/title when connected', async () => {
    isConnected.mockReturnValue(true);
    getPageInfo.mockResolvedValue({
      url: 'https://example.com',
      title: 'Example',
      cspBlocking: false,
    });

    const result = (await executePwGetPageInfo({})) as {
      success: boolean;
      url: string;
      title: string;
      cspBlocking: boolean;
    };

    expect(result.success).toBe(true);
    expect(result.url).toBe('https://example.com');
    expect(result.title).toBe('Example');
    expect(result.cspBlocking).toBe(false);
  });

  it('includes a cspHint when the page blocks unsafe-eval', async () => {
    isConnected.mockReturnValue(true);
    getPageInfo.mockResolvedValue({
      url: 'https://example.com',
      title: 'Example',
      cspBlocking: true,
    });

    const result = (await executePwGetPageInfo({})) as { cspBlocking: boolean; cspHint?: string };

    expect(result.cspBlocking).toBe(true);
    expect(result.cspHint).toBeDefined();
  });
});
