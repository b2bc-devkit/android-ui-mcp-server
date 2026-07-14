#!/usr/bin/env node
/**
 * Runs the full Vitest suite pinned to a specific ADB target: either an
 * Android emulator (AVD) or a real, physically/Wi-Fi-connected device.
 *
 * Most of the suite (tests/unit, tests/contract, tests/protocol, tests/tools)
 * mocks all ADB/UIAutomator2/WebView boundaries and always runs. In addition,
 * tests/e2e/realDevice.test.ts talks to the real target for real: it is
 * skipped by default, and only activates when MCP_TEST_SERIAL (exported by
 * this script) is set, which is exactly what these two flows are for.
 *
 * Emulator target: always uses one dedicated, predictable AVD (see
 * scripts/ensureEmulator.mjs). If it isn't already running, it is created
 * (once) and booted automatically - no manual `emulator -avd ...` step
 * needed.
 *
 * Device target: cannot be created automatically (real hardware); fails
 * fast with a clear message if no physical/Wi-Fi device is online.
 *
 * Usage:
 *   node scripts/run-tests-on-target.mjs emulator
 *   node scripts/run-tests-on-target.mjs device
 */

import { execFileSync, spawnSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { ensureDedicatedEmulatorRunning } from './ensureEmulator.mjs';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));

const NEWLINE_SPLIT_RE = /\r?\n/;
const WHITESPACE_SPLIT_RE = /\s+/;
const EMULATOR_SERIAL_RE = /^emulator-\d+$/i;

const TARGET = process.argv[2];

if (TARGET !== 'emulator' && TARGET !== 'device') {
  console.error('Usage: node scripts/run-tests-on-target.mjs <emulator|device>');
  process.exit(1);
}

function getAdbExecutable() {
  const configured = process.env.ADB_EXECUTABLE?.trim();
  if (configured) return configured;
  return process.platform === 'win32' ? 'adb.exe' : 'adb';
}

function listAdbTargets() {
  const adb = getAdbExecutable();
  let output;
  try {
    output = execFileSync(adb, ['devices'], { encoding: 'utf8', windowsHide: true, shell: false });
  } catch (error) {
    console.error(
      `[ERROR] Failed to run "${adb} devices". Is the Android SDK platform-tools on PATH?`,
    );
    console.error(error.message || error);
    process.exit(1);
  }

  return output
    .split(NEWLINE_SPLIT_RE)
    .slice(1) // drop the "List of devices attached" header
    .map((line) => line.trim())
    .filter((line) => line.length > 0 && !line.startsWith('*'))
    .map((line) => {
      const [serial, state] = line.split(WHITESPACE_SPLIT_RE);
      return { serial, state };
    })
    .filter((entry) => entry.serial);
}

function isEmulatorSerial(serial) {
  return EMULATOR_SERIAL_RE.test(serial);
}

function runTestsAgainst(serial) {
  console.log(`[INFO] Running tests against ${TARGET}: ${serial}`);

  const testEnv = {
    ...process.env,
    ANDROID_SERIAL: serial,
    MCP_TEST_SERIAL: serial,
    MCP_TEST_TARGET: TARGET,
  };

  const result = spawnSync('npm', ['test'], {
    stdio: 'inherit',
    shell: process.platform === 'win32',
    windowsHide: true,
    env: testEnv,
  });

  // After the mocked/scripted suite finishes, also connect a real MCP client
  // ("test agent") to the (auto-started if needed) MCP server over its TCP
  // bridge and drive every tool through the real protocol against this same
  // target, so the invocations show up live in the server's admin UI. This
  // is best-effort and does not affect the overall exit code unless it
  // fails to even connect/start the server (see scripts/testAgent.mjs).
  console.log(`[INFO] Running the real MCP test agent against ${TARGET}: ${serial}`);
  const testAgentResult = spawnSync(
    process.execPath,
    [path.join(SCRIPT_DIR, 'testAgent.mjs'), TARGET, serial],
    {
      stdio: 'inherit',
      windowsHide: true,
      env: testEnv,
    },
  );

  const testExitCode = result.status ?? 1;
  const testAgentExitCode = testAgentResult.status ?? 1;
  process.exit(testExitCode !== 0 ? testExitCode : testAgentExitCode);
}

async function main() {
  if (TARGET === 'emulator') {
    // Always target one dedicated, predictable AVD: reuse it if already
    // running, otherwise create (if needed) and boot it automatically.
    try {
      const serial = await ensureDedicatedEmulatorRunning(getAdbExecutable());
      runTestsAgainst(serial);
    } catch (error) {
      console.error(
        `[ERROR] Failed to set up the dedicated emulator automatically: ${error.message || error}`,
      );
      process.exit(1);
    }
    return;
  }

  // Real, physical/Wi-Fi device: can't be created automatically, so fail
  // fast with a clear message if none is online.
  const allTargets = listAdbTargets();
  const onlineTargets = allTargets.filter((t) => t.state === 'device');
  const matching = onlineTargets.filter((t) => !isEmulatorSerial(t.serial));

  if (matching.length === 0) {
    console.error(
      `[ERROR] No online physical/Wi-Fi Android device found via "${getAdbExecutable()} devices".`,
    );

    if (allTargets.length > 0) {
      console.error('Currently visible ADB targets:');
      for (const t of allTargets) {
        console.error(`  - ${t.serial} (${t.state})`);
      }
    } else {
      console.error('No ADB targets are visible at all.');
    }

    console.error(
      'Connect a device via USB with debugging enabled, or use adb_wifi_connect to pair over Wi-Fi.',
    );
    process.exit(1);
  }

  if (matching.length > 1) {
    console.warn(
      `[WARN] Multiple device targets found, using the first one: ${matching[0].serial}`,
    );
    console.warn(
      `Set ANDROID_SERIAL explicitly to pick a different one from: ${matching.map((t) => t.serial).join(', ')}`,
    );
  }

  void runTestsAgainst(matching[0].serial);
}

void main();
