import { beforeEach, describe, expect, it, vi } from 'vitest';

const listDevices = vi.fn();
const shell = vi.fn();

vi.mock('../../../src/adb/adbClient.js', () => ({
  getAdbClient: vi.fn(() => ({ listDevices, shell })),
}));

const { DevicesTool } = await import('../../../src/tools/adb/DevicesTool.js');
const executeDevices = (args: Record<string, unknown>) => new DevicesTool().execute(args);

describe('executeDevices', () => {
  beforeEach(() => {
    listDevices.mockReset();
    shell.mockReset();
  });

  it('returns enriched device list including android version for online devices', async () => {
    listDevices.mockResolvedValue([
      {
        serial: 'emulator-5554',
        state: 'device',
        product: 'sdk_gphone',
        model: 'Pixel',
        device: 'generic',
      },
      { serial: 'XYZ123', state: 'unauthorized' },
    ]);
    shell.mockResolvedValue({ success: true, output: '14\n' });

    const result = (await executeDevices({})) as {
      success: boolean;
      deviceCount: number;
      devices: Array<Record<string, unknown>>;
    };

    expect(result.success).toBe(true);
    expect(result.deviceCount).toBe(2);
    expect(result.devices[0].androidVersion).toBe('14');
    // Unauthorized devices should not attempt to query android version.
    expect(result.devices[1].androidVersion).toBeUndefined();
    expect(shell).toHaveBeenCalledTimes(1);
  });

  it('returns success:false with error message when listing devices throws', async () => {
    listDevices.mockRejectedValue(new Error('adb server not running'));

    const result = (await executeDevices({})) as { success: boolean; error: string };

    expect(result.success).toBe(false);
    expect(result.error).toBe('adb server not running');
  });

  it('handles an empty device list gracefully', async () => {
    listDevices.mockResolvedValue([]);

    const result = (await executeDevices({})) as {
      success: boolean;
      deviceCount: number;
      devices: unknown[];
    };

    expect(result.success).toBe(true);
    expect(result.deviceCount).toBe(0);
    expect(result.devices).toEqual([]);
  });
});
