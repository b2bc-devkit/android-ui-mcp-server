import { beforeAll, describe, expect, it } from 'vitest';

/**
 * Genuine end-to-end tests against a REAL, connected Android target
 * (physical device or emulator) - no ADB/UIAutomator2 mocking here.
 *
 * These tests only run when MCP_TEST_SERIAL (or ANDROID_SERIAL) is set, which
 * happens automatically via `npm run test:emulator` / `npm run test:device`
 * (see scripts/run-tests-on-target.mjs). In a normal `npm test` run (e.g. in
 * CI, where no device is attached) this whole suite is skipped rather than
 * failing, since no target is selected.
 *
 * All actions here are read-only / non-destructive (listing devices, reading
 * device info, dumping the UI hierarchy, pressing HOME) so they are safe to
 * run against a real device without side effects.
 */

const targetSerial = process.env.MCP_TEST_SERIAL || process.env.ANDROID_SERIAL;

describe.skipIf(!targetSerial)('real device/emulator end-to-end (MCP_TEST_SERIAL set)', () => {
  beforeAll(async () => {
    // Pin the shared ADB client singleton to our explicit target so every
    // tool call below - including ones whose schema has no `serial`
    // parameter (e.g. ui_getTree) - is deterministic even if more than one
    // device/emulator happens to be attached.
    const { getAdbClient } = await import('../../src/adb/adbClient.js');
    getAdbClient(targetSerial);
  });

  it('adb_devices reports the target as online and authorized', async () => {
    const { DevicesTool } = await import('../../src/tools/adb/DevicesTool.js');
    const executeDevices = (args: Record<string, unknown>) => new DevicesTool().execute(args);
    const result = (await executeDevices({})) as {
      success: boolean;
      devices: Array<{ serial: string; state: string }>;
    };

    expect(result.success).toBe(true);
    const target = result.devices.find((d) => d.serial === targetSerial);
    expect(
      target,
      `target "${targetSerial}" not found in adb_devices output: ${JSON.stringify(result.devices)}`,
    ).toBeDefined();
    expect(target?.state).toBe('device');
  }, 20000);

  it('ui_getDeviceInfo returns real, non-placeholder device/screen data', async () => {
    const { GetDeviceInfoTool } = await import('../../src/tools/ui/GetDeviceInfoTool.js');
    const executeGetDeviceInfo = (args: Record<string, unknown>) =>
      new GetDeviceInfoTool().execute(args);
    const result = (await executeGetDeviceInfo({ serial: targetSerial })) as {
      success: boolean;
      device?: { screen: { width: number; height: number } };
    };

    expect(result.success).toBe(true);
    expect(result.device?.screen.width).toBeGreaterThan(0);
    expect(result.device?.screen.height).toBeGreaterThan(0);
  }, 20000);

  it('ui_getTree dumps a real, non-empty UI hierarchy from the device', async () => {
    const { GetUiTreeTool } = await import('../../src/tools/ui/GetUiTreeTool.js');
    const executeGetUiTree = (args: Record<string, unknown>) => new GetUiTreeTool().execute(args);
    const result = (await executeGetUiTree({})) as {
      success: boolean;
      nodes?: unknown[];
    };

    expect(result.success).toBe(true);
    expect(Array.isArray(result.nodes)).toBe(true);
    expect(result.nodes?.length).toBeGreaterThan(0);
  }, 30000);

  it('ui_pressKey HOME succeeds against the real device (safe, non-destructive)', async () => {
    const { PressKeyTool } = await import('../../src/tools/ui/PressKeyTool.js');
    const executePressKey = (args: Record<string, unknown>) => new PressKeyTool().execute(args);
    const result = (await executePressKey({ key: 'home', serial: targetSerial })) as {
      success: boolean;
      error?: string;
    };

    expect(result.success, result.error).toBe(true);
  }, 15000);
});
