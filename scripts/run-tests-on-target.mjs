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
 * This script:
 *   - fails fast with a clear message if the kind of target requested
 *     (emulator vs. real device) isn't actually online, and
 *   - exports the selected device serial as ANDROID_SERIAL / MCP_TEST_SERIAL
 *     so the real-device e2e suite runs against that exact target.
 *
 * Usage:
 *   node scripts/run-tests-on-target.mjs emulator
 *   node scripts/run-tests-on-target.mjs device
 */

import { execFileSync, spawnSync } from 'node:child_process';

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
    output = execFileSync(adb, ['devices'], { encoding: 'utf8' });
  } catch (error) {
    console.error(`[ERROR] Failed to run "${adb} devices". Is the Android SDK platform-tools on PATH?`);
    console.error(error.message || error);
    process.exit(1);
  }

  return output
    .split(/\r?\n/)
    .slice(1) // drop the "List of devices attached" header
    .map((line) => line.trim())
    .filter((line) => line.length > 0 && !line.startsWith('*'))
    .map((line) => {
      const [serial, state] = line.split(/\s+/);
      return { serial, state };
    })
    .filter((entry) => entry.serial);
}

function isEmulatorSerial(serial) {
  return /^emulator-\d+$/i.test(serial);
}

const allTargets = listAdbTargets();
const onlineTargets = allTargets.filter((t) => t.state === 'device');

const matching = onlineTargets.filter((t) =>
  TARGET === 'emulator' ? isEmulatorSerial(t.serial) : !isEmulatorSerial(t.serial)
);

if (matching.length === 0) {
  const label = TARGET === 'emulator' ? 'Android emulator (AVD)' : 'physical/Wi-Fi Android device';
  console.error(`[ERROR] No online ${label} found via "${getAdbExecutable()} devices".`);

  if (allTargets.length > 0) {
    console.error('Currently visible ADB targets:');
    for (const t of allTargets) {
      console.error(`  - ${t.serial} (${t.state})`);
    }
  } else {
    console.error('No ADB targets are visible at all.');
  }

  if (TARGET === 'emulator') {
    console.error('Start an AVD first, e.g.: emulator -avd <name>');
  } else {
    console.error('Connect a device via USB with debugging enabled, or use adb_wifi_connect to pair over Wi-Fi.');
  }

  process.exit(1);
}

if (matching.length > 1) {
  console.warn(`[WARN] Multiple ${TARGET} targets found, using the first one: ${matching[0].serial}`);
  console.warn(`Set ANDROID_SERIAL explicitly to pick a different one from: ${matching.map((t) => t.serial).join(', ')}`);
}

const selectedSerial = matching[0].serial;
console.log(`[INFO] Running tests against ${TARGET}: ${selectedSerial}`);

const result = spawnSync('npm', ['test'], {
  stdio: 'inherit',
  shell: process.platform === 'win32',
  env: {
    ...process.env,
    ANDROID_SERIAL: selectedSerial,
    MCP_TEST_SERIAL: selectedSerial,
    MCP_TEST_TARGET: TARGET
  }
});

process.exit(result.status ?? 1);
