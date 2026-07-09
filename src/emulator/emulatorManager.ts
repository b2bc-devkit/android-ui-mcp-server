/**
 * Emulator (AVD) manager.
 *
 * Discovers the local Android SDK, lists configured AVDs (via `avdmanager
 * list avd`), cross-references them with currently running emulator
 * instances (via `adb devices` + `adb emu avd name`), and exposes
 * start/stop/rename/delete operations backed by `avdmanager`/`emulator`.
 *
 * This intentionally shells out to the SDK's own command-line tools rather
 * than re-implementing AVD config parsing, mirroring the approach already
 * used by `scripts/ensureEmulator.mjs` for test infrastructure.
 */

import { execa } from 'execa';
import { existsSync, readdirSync } from 'node:fs';
import * as path from 'node:path';
import * as os from 'node:os';

/** A single Android Virtual Device as reported by `avdmanager list avd`. */
export interface EmulatorAvd {
  /** AVD name (as used by `-avd <name>` and `avdmanager`). */
  name: string;
  /** Absolute path to the AVD's `.avd` directory, if known. */
  path: string | null;
  /** Human-readable target description (e.g. "Google APIs (Google Inc.)"). */
  target: string | null;
  /** Android version string (e.g. "Android 14.0 (UpsideDownCake)"). */
  based: string | null;
  /** Tag/ABI string (e.g. "google_apis/x86_64"). */
  tagAbi: string | null;
  /** Whether this AVD currently has a running emulator instance. */
  running: boolean;
  /** The ADB serial of the running instance (e.g. "emulator-5554"), if running. */
  serial: string | null;
}

function isWindows(): boolean {
  return process.platform === 'win32';
}

/** Locates the local Android SDK root via env vars or common per-OS install paths. */
function findAndroidSdkRoot(): string | null {
  const candidates = [
    process.env.ANDROID_SDK_ROOT,
    process.env.ANDROID_HOME,
    isWindows() ? path.join(process.env.LOCALAPPDATA || '', 'Android', 'Sdk') : null,
    process.platform === 'darwin' ? path.join(os.homedir(), 'Library', 'Android', 'sdk') : null,
    !isWindows() && process.platform !== 'darwin' ? path.join(os.homedir(), 'Android', 'Sdk') : null
  ].filter((candidate): candidate is string => Boolean(candidate));

  return candidates.find((candidate) => existsSync(candidate)) || null;
}

function findCmdlineToolsBinDirs(sdkRoot: string): string[] {
  const dirs: string[] = [];
  const base = path.join(sdkRoot, 'cmdline-tools');
  if (existsSync(base)) {
    for (const entry of readdirSync(base, { withFileTypes: true })) {
      if (entry.isDirectory()) {
        dirs.push(path.join(base, entry.name, 'bin'));
      }
    }
  }
  dirs.push(path.join(sdkRoot, 'tools', 'bin')); // legacy SDK layout
  return dirs.filter((dir) => existsSync(dir));
}

/** Locates a cmdline-tool (`avdmanager`/`sdkmanager`) binary within the SDK. */
function findCmdlineTool(sdkRoot: string, toolName: string): string | null {
  const names = isWindows() ? [`${toolName}.bat`] : [toolName];
  for (const dir of findCmdlineToolsBinDirs(sdkRoot)) {
    for (const name of names) {
      const candidate = path.join(dir, name);
      if (existsSync(candidate)) return candidate;
    }
  }
  return null;
}

/** Locates the `emulator` binary within the SDK. */
function findEmulatorBinary(sdkRoot: string): string | null {
  const candidate = path.join(sdkRoot, 'emulator', isWindows() ? 'emulator.exe' : 'emulator');
  return existsSync(candidate) ? candidate : null;
}

/** Runs a cmdline-tool `.bat`/binary hidden (no console flash on Windows) via execa. */
async function runCmdlineTool(
  toolPath: string,
  args: string[],
  options: { input?: string } = {}
): Promise<{ exitCode: number | undefined; stdout: string; stderr: string }> {
  // avdmanager/sdkmanager require JDK 17+; if JAVA_HOME points at an older
  // JDK, unset it so the launcher scripts resolve `java` from PATH instead.
  const { JAVA_HOME: _ignored, ...envWithoutJavaHome } = process.env;
  const env = { ...envWithoutJavaHome, SKIP_JDK_VERSION_CHECK: '1' };

  const result = await execa(toolPath, args, {
    reject: false,
    windowsHide: true,
    env,
    input: options.input
  });

  return {
    exitCode: result.exitCode,
    stdout: String(result.stdout || ''),
    stderr: String(result.stderr || '')
  };
}

/** Parses the block-based output of `avdmanager list avd` into structured entries. */
function parseAvdList(output: string): EmulatorAvd[] {
  const avds: EmulatorAvd[] = [];
  const blocks = output.split(/^-+$/m);

  for (const block of blocks) {
    const nameMatch = block.match(/Name:\s*(.+)/);
    if (!nameMatch) continue;

    const pathMatch = block.match(/Path:\s*(.+)/);
    const targetMatch = block.match(/Target:\s*(.+)/);
    const basedMatch = block.match(/Based on:\s*([^\n\r]+?)(?:\s+Tag\/ABI:.*)?$/m);
    const tagAbiMatch = block.match(/Tag\/ABI:\s*(.+)/);

    avds.push({
      name: nameMatch[1].trim(),
      path: pathMatch ? pathMatch[1].trim() : null,
      target: targetMatch ? targetMatch[1].trim() : null,
      based: basedMatch ? basedMatch[1].trim() : null,
      tagAbi: tagAbiMatch ? tagAbiMatch[1].trim() : null,
      running: false,
      serial: null
    });
  }

  return avds;
}

/** Lists ADB targets (serial + state) via `adb devices`. */
async function listAdbTargets(adbExecutable: string): Promise<{ serial: string; state: string }[]> {
  const result = await execa(adbExecutable, ['devices'], { reject: false, windowsHide: true });
  return String(result.stdout || '')
    .split(/\r?\n/)
    .slice(1)
    .map((line) => line.trim())
    .filter((line) => line.length > 0 && !line.startsWith('*'))
    .map((line) => {
      const [serial, state] = line.split(/\s+/);
      return { serial, state };
    })
    .filter((entry): entry is { serial: string; state: string } => Boolean(entry.serial));
}

/** Identifies which AVD a running emulator serial corresponds to via `adb emu avd name`. */
async function getRunningAvdName(adbExecutable: string, serial: string): Promise<string | null> {
  const result = await execa(adbExecutable, ['-s', serial, 'emu', 'avd', 'name'], { reject: false, windowsHide: true });
  if (result.exitCode !== 0) return null;
  const firstLine = String(result.stdout || '')
    .split(/\r?\n/)
    .map((line) => line.trim())
    .find((line) => line.length > 0 && line !== 'OK');
  return firstLine || null;
}

/**
 * Lists all configured AVDs, cross-referenced with currently running
 * emulator instances (adb serial + running state).
 *
 * @param adbExecutable - Path to (or name of) the `adb` binary, used to
 *   detect which AVDs currently have a running instance.
 */
export async function listAvds(adbExecutable: string): Promise<EmulatorAvd[]> {
  const sdkRoot = findAndroidSdkRoot();
  if (!sdkRoot) {
    throw new Error(
      'Could not locate an Android SDK (checked ANDROID_SDK_ROOT, ANDROID_HOME, and common install paths).'
    );
  }

  const avdManagerPath = findCmdlineTool(sdkRoot, 'avdmanager');
  if (!avdManagerPath) {
    throw new Error(
      `Android SDK found at "${sdkRoot}" but "avdmanager" was not found. `
      + 'Install cmdline-tools via Android Studio > SDK Manager > SDK Tools.'
    );
  }

  const result = await runCmdlineTool(avdManagerPath, ['list', 'avd']);
  const avds = parseAvdList(result.stdout);

  const emulatorTargets = (await listAdbTargets(adbExecutable)).filter(
    (target) => target.state === 'device' && /^emulator-\d+$/i.test(target.serial)
  );

  const runningNames = new Map<string, string>();
  for (const target of emulatorTargets) {
    const avdName = await getRunningAvdName(adbExecutable, target.serial);
    if (avdName) runningNames.set(avdName, target.serial);
  }

  for (const avd of avds) {
    const serial = runningNames.get(avd.name);
    if (serial) {
      avd.running = true;
      avd.serial = serial;
    }
  }

  return avds;
}

/** Renames an AVD (config + directory) via `avdmanager move avd -n <name> -r <newName>`. */
export async function renameAvd(name: string, newName: string): Promise<void> {
  const sdkRoot = findAndroidSdkRoot();
  if (!sdkRoot) throw new Error('Could not locate an Android SDK.');
  const avdManagerPath = findCmdlineTool(sdkRoot, 'avdmanager');
  if (!avdManagerPath) throw new Error('avdmanager not found in the Android SDK.');

  const result = await runCmdlineTool(avdManagerPath, ['move', 'avd', '-n', name, '-r', newName]);
  if (result.exitCode !== 0) {
    throw new Error(result.stderr.trim() || result.stdout.trim() || `avdmanager move failed (exit ${result.exitCode}).`);
  }
}

/** Deletes an AVD via `avdmanager delete avd -n <name>`. */
export async function deleteAvd(name: string): Promise<void> {
  const sdkRoot = findAndroidSdkRoot();
  if (!sdkRoot) throw new Error('Could not locate an Android SDK.');
  const avdManagerPath = findCmdlineTool(sdkRoot, 'avdmanager');
  if (!avdManagerPath) throw new Error('avdmanager not found in the Android SDK.');

  const result = await runCmdlineTool(avdManagerPath, ['delete', 'avd', '-n', name]);
  if (result.exitCode !== 0) {
    throw new Error(result.stderr.trim() || result.stdout.trim() || `avdmanager delete failed (exit ${result.exitCode}).`);
  }
}

/**
 * Boots an AVD headlessly (no window) as a detached background process.
 * Returns immediately once the process has been spawned — callers should
 * poll `listAvds()` to observe when it becomes visible in `adb devices`.
 */
export function startAvd(name: string): void {
  const sdkRoot = findAndroidSdkRoot();
  if (!sdkRoot) throw new Error('Could not locate an Android SDK.');
  const emulatorPath = findEmulatorBinary(sdkRoot);
  if (!emulatorPath) throw new Error('The "emulator" binary was not found in the Android SDK.');

  const args = ['-avd', name, '-no-window', '-no-audio', '-no-boot-anim', '-gpu', 'swiftshader_indirect'];

  const subprocess = execa(emulatorPath, args, {
    detached: !isWindows(),
    windowsHide: true,
    stdio: 'ignore',
    cleanup: false
  });
  subprocess.unref();
}

/** Stops a running emulator instance via `adb -s <serial> emu kill`. */
export async function stopAvd(adbExecutable: string, serial: string): Promise<void> {
  const result = await execa(adbExecutable, ['-s', serial, 'emu', 'kill'], { reject: false, windowsHide: true });
  if (result.exitCode !== 0) {
    throw new Error(result.stderr.trim() || result.stdout.trim() || `Failed to stop emulator "${serial}".`);
  }
}
