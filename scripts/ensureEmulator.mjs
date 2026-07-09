/**
 * Ensures a dedicated Android emulator (AVD) exists and is booted, creating
 * and/or booting it automatically if needed.
 *
 * The AVD is named MCP_EMULATOR_AVD_NAME (default: "mcp_test_avd") so it is
 * always the exact same, predictable target across runs - re-created only
 * once, then reused/rebooted on every subsequent `npm run test:emulator`.
 *
 * Requires an Android SDK with the "emulator" package and command-line
 * tools (avdmanager) installed (both are optional components you can add
 * via Android Studio > SDK Manager, or `sdkmanager --install`). If no
 * system image is installed either, one is downloaded automatically via
 * sdkmanager (this can take a while on first run).
 */

import { spawn, spawnSync } from 'node:child_process';
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  openSync,
  readdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const AVD_NAME = process.env.MCP_EMULATOR_AVD_NAME || 'mcp_test_avd';
const BOOT_TIMEOUT_MS = Number(process.env.MCP_EMULATOR_BOOT_TIMEOUT_MS) || 180000;
const DEFAULT_SYSTEM_IMAGE =
  process.env.MCP_EMULATOR_SYSTEM_IMAGE || 'system-images;android-34;google_apis;x86_64';

const NEWLINE_SPLIT_RE = /\r?\n/;
const WHITESPACE_SPLIT_RE = /\s+/;
const EMULATOR_SERIAL_RE = /^emulator-\d+$/i;

// Prefer the ABI that runs natively (fastest) on the current host.
const PREFERRED_ABIS =
  process.arch === 'arm64' ? ['arm64-v8a', 'x86_64', 'x86'] : ['x86_64', 'x86', 'arm64-v8a'];

export function isWindows() {
  return process.platform === 'win32';
}

/**
 * Wraps spawnSync so that on Windows NO console window ever pops up — not for
 * the immediate child, nor for grandchildren (e.g. java.exe launched by a
 * .bat file, or qemu launched by the emulator).
 *
 * Key points:
 *  - windowsHide:true sets CREATE_NO_WINDOW on the spawned process, so it
 *    gets no console and grandchildren can't inherit one.
 *  - For .bat files (sdkmanager, avdmanager) we DON'T use shell:true (which
 *    would spawn cmd.exe and can leak a window for the grandchild java.exe).
 *    Instead we invoke cmd.exe /c explicitly with windowsHide:true, giving
 *    us full control over the cmd.exe creation flags.
 *  - We never use detached:true on Windows — it creates a new process group
 *    which can trigger a new console host window for GUI-ish children like
 *    emulator.exe/qemu. Windows child processes survive parent exit anyway,
 *    so detached is unnecessary.
 */
export function hiddenSpawnSync(cmd, args, opts = {}) {
  if (isWindows()) {
    const isBat = cmd.toLowerCase().endsWith('.bat');
    if (isBat) {
      // Wrap .bat in cmd.exe /c so we control the creation flags of the
      // cmd.exe that runs the batch file (and its java.exe grandchild).
      return spawnSync('cmd.exe', ['/d', '/c', cmd, ...args], {
        ...opts,
        shell: false,
        windowsHide: true,
      });
    }
    return spawnSync(cmd, args, { ...opts, shell: false, windowsHide: true });
  }
  return spawnSync(cmd, args, opts);
}

/**
 * Wraps spawn (async) with the same window-hiding guarantees as
 * hiddenSpawnSync. Used for the emulator boot.
 */
function hiddenSpawn(cmd, args, opts = {}) {
  if (isWindows()) {
    // On Windows, do NOT use detached:true — it creates a new process
    // group that can cause a console window for the emulator/qemu child.
    // Windows child processes survive parent exit regardless, so detached
    // is not needed.
    const { detached: _drop, ...rest } = opts;
    return spawn(cmd, args, { ...rest, shell: false, windowsHide: true });
  }
  return spawn(cmd, args, opts);
}

// avdmanager/sdkmanager require a JDK 17+. If JAVA_HOME points at an older
// JDK (common on dev machines juggling multiple JDKs for other projects),
// unset it so the launcher scripts fall back to resolving `java` from PATH
// instead - and skip the (occasionally buggy) version self-check as a
// last-resort safety net.
const { JAVA_HOME: _ignoredJavaHome, ...envWithoutJavaHome } = process.env;
export const CMDLINE_TOOLS_ENV = { ...envWithoutJavaHome, SKIP_JDK_VERSION_CHECK: '1' };

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export function findAndroidSdkRoot() {
  const candidates = [
    process.env.ANDROID_SDK_ROOT,
    process.env.ANDROID_HOME,
    isWindows() ? path.join(process.env.LOCALAPPDATA || '', 'Android', 'Sdk') : null,
    process.platform === 'darwin' ? path.join(os.homedir(), 'Library', 'Android', 'sdk') : null,
    !isWindows() && process.platform !== 'darwin'
      ? path.join(os.homedir(), 'Android', 'Sdk')
      : null,
  ].filter(Boolean);

  return candidates.find((p) => existsSync(p)) || null;
}

function findCmdlineToolsBinDirs(sdkRoot) {
  const dirs = [];
  const base = path.join(sdkRoot, 'cmdline-tools');
  if (existsSync(base)) {
    for (const entry of readdirSync(base, { withFileTypes: true })) {
      if (entry.isDirectory()) {
        dirs.push(path.join(base, entry.name, 'bin'));
      }
    }
  }
  dirs.push(path.join(sdkRoot, 'tools', 'bin')); // legacy SDK layout
  return dirs.filter((d) => existsSync(d));
}

export function findCmdlineTool(sdkRoot, toolName) {
  const names = isWindows() ? [`${toolName}.bat`] : [toolName];
  for (const dir of findCmdlineToolsBinDirs(sdkRoot)) {
    for (const name of names) {
      const candidate = path.join(dir, name);
      if (existsSync(candidate)) return candidate;
    }
  }
  return null;
}

function findEmulatorBinary(sdkRoot) {
  const candidate = path.join(sdkRoot, 'emulator', isWindows() ? 'emulator.exe' : 'emulator');
  return existsSync(candidate) ? candidate : null;
}

/**
 * Downloads and installs the Android cmdline-tools (which provide
 * avdmanager/sdkmanager) into <sdk>/cmdline-tools/latest, fully
 * automatically, by scraping the current download URL from Google's own
 * developer.android.com download page (the version number in the filename
 * changes over time, so it can't be hardcoded).
 */
export async function downloadAndInstallCmdlineTools(sdkRoot) {
  const platformSlug = isWindows() ? 'win' : process.platform === 'darwin' ? 'mac' : 'linux';
  console.log(
    '[INFO] Android cmdline-tools (avdmanager/sdkmanager) not found - downloading them automatically...',
  );

  let pageHtml;
  try {
    const pageResponse = await fetch('https://developer.android.com/studio');
    pageHtml = await pageResponse.text();
  } catch (error) {
    throw new Error(
      `Could not reach developer.android.com to find the cmdline-tools download URL: ${error.message || error}`,
    );
  }

  const urlMatch = pageHtml.match(
    new RegExp(
      `https://dl\\.google\\.com/android/repository/commandlinetools-${platformSlug}-\\d+_latest\\.zip`,
    ),
  );
  if (!urlMatch) {
    throw new Error(
      'Could not find the cmdline-tools download URL on developer.android.com. ' +
        'Install cmdline-tools manually via Android Studio > SDK Manager > SDK Tools, then retry.',
    );
  }

  const downloadUrl = urlMatch[0];
  console.log(`[INFO] Downloading ${downloadUrl} ...`);

  const zipResponse = await fetch(downloadUrl);
  if (!zipResponse.ok) {
    throw new Error(
      `Failed to download cmdline-tools from ${downloadUrl}: HTTP ${zipResponse.status}`,
    );
  }
  const zipBuffer = Buffer.from(await zipResponse.arrayBuffer());

  const tmpDir = mkdtempSync(path.join(os.tmpdir(), 'mcp-cmdline-tools-'));
  const zipPath = path.join(tmpDir, 'cmdline-tools.zip');
  writeFileSync(zipPath, zipBuffer);

  console.log('[INFO] Extracting cmdline-tools...');
  const extractDir = path.join(tmpDir, 'extracted');
  mkdirSync(extractDir, { recursive: true });

  if (isWindows()) {
    const result = hiddenSpawnSync(
      'powershell',
      [
        '-NoProfile',
        '-Command',
        `Expand-Archive -LiteralPath '${zipPath}' -DestinationPath '${extractDir}' -Force`,
      ],
      { stdio: 'inherit' },
    );
    if (result.status !== 0) {
      throw new Error('Failed to extract cmdline-tools.zip via PowerShell Expand-Archive.');
    }
  } else {
    const result = spawnSync('unzip', ['-q', zipPath, '-d', extractDir], { stdio: 'inherit' });
    if (result.status !== 0) {
      throw new Error(
        'Failed to extract cmdline-tools.zip via unzip. Install the "unzip" utility, or extract it manually.',
      );
    }
  }

  // The zip's top-level folder is named "cmdline-tools"; Google's own
  // recommended final SDK layout is <sdk>/cmdline-tools/latest/...
  const extractedRoot = path.join(extractDir, 'cmdline-tools');
  const destDir = path.join(sdkRoot, 'cmdline-tools', 'latest');
  mkdirSync(path.dirname(destDir), { recursive: true });
  if (existsSync(destDir)) {
    rmSync(destDir, { recursive: true, force: true });
  }
  renameSync(extractedRoot, destDir);
  rmSync(tmpDir, { recursive: true, force: true });

  console.log(`[INFO] Installed cmdline-tools to "${destDir}".`);
  return findCmdlineTool(sdkRoot, 'avdmanager');
}

/** Scans <sdk>/system-images/<api>/<tag>/<abi> for any already-installed image. */
function findInstalledSystemImage(sdkRoot) {
  const base = path.join(sdkRoot, 'system-images');
  if (!existsSync(base)) return null;

  const listDirs = (dir) =>
    readdirSync(dir, { withFileTypes: true })
      .filter((e) => e.isDirectory())
      .map((e) => e.name);

  const apiDirs = listDirs(base).sort(
    (a, b) => (parseInt(b.replace(/\D/g, ''), 10) || 0) - (parseInt(a.replace(/\D/g, ''), 10) || 0),
  );

  for (const apiDir of apiDirs) {
    const tagDirs = listDirs(path.join(base, apiDir)).sort((a, b) => {
      const score = (t) =>
        t === 'google_apis' ? 0 : t === 'default' ? 1 : t === 'google_apis_playstore' ? 2 : 3;
      return score(a) - score(b);
    });

    for (const tagDir of tagDirs) {
      const abiDirs = listDirs(path.join(base, apiDir, tagDir));
      const abi = PREFERRED_ABIS.find((candidate) => abiDirs.includes(candidate));
      if (abi) {
        return `system-images;${apiDir};${tagDir};${abi}`;
      }
    }
  }

  return null;
}

function installSystemImage(sdkManagerPath, imageId) {
  console.log(
    `[INFO] No installed Android system image found. Installing "${imageId}" via sdkmanager (this can take a while)...`,
  );
  const result = hiddenSpawnSync(sdkManagerPath, [imageId], {
    stdio: ['pipe', 'inherit', 'inherit'],
    env: CMDLINE_TOOLS_ENV,
    // Auto-accept any license prompts sdkmanager may print.
    input: `${'y\n'.repeat(20)}`,
  });

  if (result.status !== 0) {
    throw new Error(`sdkmanager failed to install "${imageId}" (exit code ${result.status}).`);
  }
}

function avdExists(avdManagerPath) {
  const result = hiddenSpawnSync(avdManagerPath, ['list', 'avd'], {
    encoding: 'utf8',
    env: CMDLINE_TOOLS_ENV,
  });
  return (result.stdout || '').includes(`Name: ${AVD_NAME}`);
}

function createAvd(avdManagerPath, imageId) {
  console.log(`[INFO] Creating dedicated AVD "${AVD_NAME}" (${imageId})...`);
  const result = hiddenSpawnSync(
    avdManagerPath,
    ['create', 'avd', '-n', AVD_NAME, '-k', imageId, '--force'],
    {
      stdio: ['pipe', 'inherit', 'inherit'],
      env: CMDLINE_TOOLS_ENV,
      // Answer "no" to the "create a custom hardware profile?" prompt.
      input: 'no\n',
    },
  );

  if (result.status !== 0) {
    throw new Error(`avdmanager failed to create AVD "${AVD_NAME}" (exit code ${result.status}).`);
  }
}

function listAdbTargets(adbExecutable) {
  const result = hiddenSpawnSync(adbExecutable, ['devices'], { encoding: 'utf8' });
  return (result.stdout || '')
    .split(NEWLINE_SPLIT_RE)
    .slice(1)
    .map((line) => line.trim())
    .filter((line) => line.length > 0 && !line.startsWith('*'))
    .map((line) => {
      const [serial, state] = line.split(WHITESPACE_SPLIT_RE);
      return { serial, state };
    })
    .filter((entry) => entry.serial);
}

/** Uses the documented `adb emu avd name` console pass-through to identify which AVD a running emulator serial is. */
function getRunningAvdName(adbExecutable, serial) {
  const result = hiddenSpawnSync(adbExecutable, ['-s', serial, 'emu', 'avd', 'name'], {
    encoding: 'utf8',
  });
  if (result.status !== 0) return null;
  const firstLine = (result.stdout || '')
    .split(NEWLINE_SPLIT_RE)
    .map((l) => l.trim())
    .find((l) => l.length > 0 && l !== 'OK');
  return firstLine || null;
}

function findOnlineDedicatedEmulatorSerial(adbExecutable) {
  const online = listAdbTargets(adbExecutable).filter(
    (t) => t.state === 'device' && EMULATOR_SERIAL_RE.test(t.serial),
  );
  for (const target of online) {
    if (getRunningAvdName(adbExecutable, target.serial) === AVD_NAME) {
      return target.serial;
    }
  }
  return null;
}

function bootEmulatorDetached(emulatorPath) {
  const logPath = path.join(os.tmpdir(), `mcp-emulator-${AVD_NAME}.log`);
  const logFd = openSync(logPath, 'a');
  console.log(
    `[INFO] Booting emulator AVD "${AVD_NAME}" headlessly (this can take a minute)... Logs: ${logPath}`,
  );

  const emulatorArgs = [
    '-avd',
    AVD_NAME,
    '-no-window',
    '-no-audio',
    '-no-boot-anim',
    '-gpu',
    'swiftshader_indirect',
    '-no-snapshot-save',
  ];

  // hiddenSpawn drops detached:true on Windows (it creates a new process
  // group that triggers a console host window for emulator.exe and its
  // qemu child). Windows child processes survive parent exit anyway, so
  // detached is not needed. On non-Windows, hiddenSpawn keeps detached.
  const child = hiddenSpawn(emulatorPath, emulatorArgs, {
    detached: !isWindows(),
    stdio: ['ignore', logFd, logFd],
  });
  child.unref();
}

async function waitForEmulatorBoot(adbExecutable, timeoutMs) {
  const deadline = Date.now() + timeoutMs;

  let serial = null;
  while (Date.now() < deadline) {
    const online = listAdbTargets(adbExecutable).filter((t) => EMULATOR_SERIAL_RE.test(t.serial));
    const candidate = online.find((t) => getRunningAvdName(adbExecutable, t.serial) === AVD_NAME);
    if (candidate) {
      serial = candidate.serial;
      break;
    }
    // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
    await sleep(2000);
  }
  if (!serial) {
    throw new Error(`Timed out waiting for AVD "${AVD_NAME}" to appear in "adb devices".`);
  }

  while (Date.now() < deadline) {
    const result = hiddenSpawnSync(
      adbExecutable,
      ['-s', serial, 'shell', 'getprop', 'sys.boot_completed'],
      { encoding: 'utf8' },
    );
    if ((result.stdout || '').trim() === '1') {
      return serial;
    }
    // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
    await sleep(3000);
  }

  throw new Error(`Timed out waiting for AVD "${AVD_NAME}" (${serial}) to finish booting.`);
}

/**
 * Ensures the dedicated MCP test AVD exists and is running, creating and/or
 * booting it automatically as needed, and returns its ADB serial.
 */
export async function ensureDedicatedEmulatorRunning(adbExecutable) {
  const alreadyRunning = findOnlineDedicatedEmulatorSerial(adbExecutable);
  if (alreadyRunning) {
    console.log(
      `[INFO] Reusing already-running dedicated emulator "${AVD_NAME}" (${alreadyRunning}).`,
    );
    return alreadyRunning;
  }

  const sdkRoot = findAndroidSdkRoot();
  if (!sdkRoot) {
    throw new Error(
      'Could not locate an Android SDK (checked ANDROID_SDK_ROOT, ANDROID_HOME, and common install paths). ' +
        'Install Android Studio (or the command-line tools) or set ANDROID_SDK_ROOT, then retry.',
    );
  }

  const emulatorPath = findEmulatorBinary(sdkRoot);
  if (!emulatorPath) {
    throw new Error(
      `Android SDK found at "${sdkRoot}" but is missing the "emulator" package. ` +
        'Install it via Android Studio > SDK Manager > SDK Tools, then retry.',
    );
  }

  let avdManagerPath = findCmdlineTool(sdkRoot, 'avdmanager');
  if (!avdManagerPath) {
    // avdmanager/sdkmanager are a small, separately-installable package;
    // download and install them automatically rather than requiring a
    // manual step.
    avdManagerPath = await downloadAndInstallCmdlineTools(sdkRoot);
    if (!avdManagerPath) {
      throw new Error(
        `Downloaded cmdline-tools into "${path.join(sdkRoot, 'cmdline-tools', 'latest')}" but could not find avdmanager inside it. ` +
          'Install cmdline-tools manually via Android Studio > SDK Manager > SDK Tools, then retry.',
      );
    }
  }

  if (!avdExists(avdManagerPath)) {
    let imageId = findInstalledSystemImage(sdkRoot);
    if (!imageId) {
      const sdkManagerPath = findCmdlineTool(sdkRoot, 'sdkmanager');
      if (!sdkManagerPath) {
        throw new Error(
          `No Android system image is installed under "${path.join(sdkRoot, 'system-images')}" and sdkmanager was not ` +
            'found to install one automatically. Install a system image via Android Studio > SDK Manager > SDK Platforms, then retry.',
        );
      }
      installSystemImage(sdkManagerPath, DEFAULT_SYSTEM_IMAGE);
      imageId = DEFAULT_SYSTEM_IMAGE;
    }
    createAvd(avdManagerPath, imageId);
  } else {
    console.log(`[INFO] Dedicated AVD "${AVD_NAME}" already exists, booting it...`);
  }

  bootEmulatorDetached(emulatorPath);
  const serial = await waitForEmulatorBoot(adbExecutable, BOOT_TIMEOUT_MS);
  console.log(`[INFO] Dedicated emulator "${AVD_NAME}" is online as ${serial}.`);
  return serial;
}
