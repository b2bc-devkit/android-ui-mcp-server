import { beforeEach, describe, expect, it, vi } from 'vitest';

const getLogicalScreenSize = vi.fn();
const clickAt = vi.fn();
const click = vi.fn();

vi.mock('../../../src/adb/adbClient.js', () => ({
  getAdbClient: vi.fn(() => ({ getLogicalScreenSize })),
}));

vi.mock('../../../src/ui/uiAutomatorBridge.js', () => ({
  getUiAutomatorBridge: vi.fn(() => ({ clickAt, click })),
}));

const { ClickTool } = await import('../../../src/tools/ui/ClickTool.js');

const SELECTOR_OR_XY_RE = /selector or x\/y/i;
const INVALID_XPATH_RE = /Invalid XPath selector/;
const executeClick = (args: Record<string, unknown>) => new ClickTool().execute(args);

describe('executeClick', () => {
  beforeEach(() => {
    getLogicalScreenSize.mockReset();
    clickAt.mockReset();
    click.mockReset();
  });

  it('fails with a clear error when neither selector nor coordinates are provided', async () => {
    const result = (await executeClick({})) as { success: boolean; error: string };
    expect(result.success).toBe(false);
    expect(result.error).toMatch(SELECTOR_OR_XY_RE);
  });

  it('rejects out-of-bounds coordinates before attempting a tap', async () => {
    getLogicalScreenSize.mockResolvedValue({ width: 1080, height: 1920, isOverride: false });

    const result = (await executeClick({ x: 5000, y: 100 })) as {
      success: boolean;
      errorCode: string;
    };

    expect(result.success).toBe(false);
    expect(result.errorCode).toBe('OUT_OF_BOUNDS');
    expect(clickAt).not.toHaveBeenCalled();
  });

  it('taps at valid coordinates within screen bounds', async () => {
    getLogicalScreenSize.mockResolvedValue({ width: 1080, height: 1920, isOverride: false });
    clickAt.mockResolvedValue({ success: true });

    const result = (await executeClick({ x: 100, y: 200 })) as {
      success: boolean;
      x: number;
      y: number;
    };

    expect(result.success).toBe(true);
    expect(result.x).toBe(100);
    expect(result.y).toBe(200);
    expect(clickAt).toHaveBeenCalledWith(100, 200);
  });

  it('rejects an invalid xpath selector without touching the bridge', async () => {
    const result = (await executeClick({ selector: '///[[[' })) as {
      success: boolean;
      error: string;
    };
    expect(result.success).toBe(false);
    expect(result.error).toMatch(INVALID_XPATH_RE);
    expect(click).not.toHaveBeenCalled();
  });

  it('clicks by selector and returns matched element info', async () => {
    click.mockResolvedValue({
      success: true,
      x: 42,
      y: 84,
      element: { text: 'OK', resourceId: 'id/ok', className: 'Button', contentDesc: '' },
    });

    const result = (await executeClick({ selector: '//node[@text="OK"]' })) as {
      success: boolean;
      x: number;
      y: number;
      element: { text: string };
    };

    expect(result.success).toBe(true);
    expect(result.x).toBe(42);
    expect(result.element.text).toBe('OK');
  });

  it('propagates a selector-not-found failure from the bridge', async () => {
    click.mockResolvedValue({ success: false, error: 'No element matched selector' });

    const result = (await executeClick({ selector: '//node[@text="Missing"]' })) as {
      success: boolean;
      error: string;
    };

    expect(result.success).toBe(false);
    expect(result.error).toBe('No element matched selector');
  });

  it('returns success:false instead of throwing when the bridge rejects', async () => {
    click.mockRejectedValue(new Error('device disconnected'));

    const result = (await executeClick({ selector: '//node[@text="X"]' })) as {
      success: boolean;
      error: string;
    };

    expect(result.success).toBe(false);
    expect(result.error).toBe('device disconnected');
  });
});
