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

import { existsSync, readdirSync } from 'node:fs';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as os from 'node:os';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as path from 'node:path';
import { execa } from 'execa';

const SPLIT_CRLF_RE = /\r?\n/;
const JAVA_VERSION_RE = /version\s+"(\d+)(?:\.(\d+))?/;
const AVD_BLOCK_SEPARATOR_RE = /^-+$/m;
const AVD_NAME_RE = /Name:\s*(.+)/;
const AVD_PATH_RE = /Path:\s*(.+)/;
const AVD_TARGET_RE = /Target:\s*(.+)/;
const AVD_BASED_ON_RE = /Based on:\s*([^\n\r]+?)(?:\s+Tag\/ABI:.*)?$/m;
const AVD_TAG_ABI_RE = /Tag\/ABI:\s*(.+)/;
const WHITESPACE_SPLIT_RE = /\s+/;
const EMULATOR_SERIAL_RE = /^emulator-\d+$/i;
const INSTALLED_PACKAGES_RE = /^Installed packages:/;
const AVAILABLE_PACKAGES_RE = /^Available Packages:/;
const AVAILABLE_UPDATES_RE = /^Available Updates:/;
const DONE_RE = /^done$/;
const DEVICE_ID_RE = /^id:\s+\d+\s+or\s+"([^"]+)"/;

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
    !isWindows() && process.platform !== 'darwin'
      ? path.join(os.homedir(), 'Android', 'Sdk')
      : null,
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

/** Parses the major version from `java -version` output (e.g. "11.0.24" → 11, "25.0.3" → 25, "1.8.0" → 8). */
function parseJavaMajorVersion(versionOutput: string): number | null {
  // `java -version` prints to stderr; format: `openjdk version "25.0.3"` or `java version "1.8.0_421"`
  const match = versionOutput.match(JAVA_VERSION_RE);
  if (!match) return null;
  const major = parseInt(match[1], 10);
  const minor = parseInt(match[2] || '0', 10);
  // Pre-Java-9 used "1.8.0" format where the real major is the minor
  return major === 1 ? minor : major;
}

/** Tests whether the `java` at the given path (or PATH if null) is Java 17+. */
async function checkJavaVersion(javaHome: string | null): Promise<boolean> {
  try {
    const javaExe = javaHome
      ? path.join(javaHome, 'bin', isWindows() ? 'java.exe' : 'java')
      : 'java';
    if (javaHome && !existsSync(javaExe)) return false;
    // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
    const result = await execa(javaExe, ['-version'], { reject: false, windowsHide: true });
    const combined = `${result.stdout || ''}\n${result.stderr || ''}`;
    const major = parseJavaMajorVersion(combined);
    return major !== null && major >= 17;
  } catch {
    return false;
  }
}

/**
 * Finds a Java 17+ installation suitable for running avdmanager/sdkmanager.
 *
 * Search order:
 *  1. `JAVA_HOME` env var (if it points at Java 17+)
 *  2. `java` from PATH (if it's Java 17+ — resolves its actual install path)
 *  3. Android Studio's bundled JBR (common per-OS locations)
 *  4. Common JDK install directories (scoop, Eclipse Adoptium, Corretto, etc.)
 *
 * Returns the JAVA_HOME path to use, or `null` if no Java 17+ was found.
 */
// biome-ignore lint/complexity/noExcessiveCognitiveComplexity: searches multiple JDK install locations across platforms
async function findJava17Plus(_sdkRoot: string): Promise<string | null> {
  // 1. Check JAVA_HOME
  if (process.env.JAVA_HOME && (await checkJavaVersion(process.env.JAVA_HOME))) {
    return process.env.JAVA_HOME;
  }

  // 2. Check java from PATH — if it's 17+, resolve its actual install path
  //    (can't just return null because .bat launcher scripts may resolve
  //    `java.exe` differently than Node's execa due to scoop shims etc.)
  const pathJavaHome = await resolveJavaHomeFromPath();
  if (pathJavaHome) return pathJavaHome;

  // 3. Android Studio bundled JBR
  const jbrCandidates = isWindows()
    ? [
        path.join(
          process.env.ProgramFiles || 'C:\\Program Files',
          'Android',
          'Android Studio',
          'jbr',
        ),
        path.join(
          process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)',
          'Android',
          'Android Studio',
          'jbr',
        ),
        path.join(process.env.LOCALAPPDATA || '', 'Programs', 'Android Studio', 'jbr'),
      ]
    : process.platform === 'darwin'
      ? ['/Applications/Android Studio.app/Contents/jbr/Contents/Home']
      : [path.join(os.homedir(), '.local', 'share', 'android-studio', 'jbr')];
  for (const jbr of jbrCandidates) {
    // biome-ignore lint/performance/noAwaitInLoops: sequential search returns first match
    if (existsSync(jbr) && (await checkJavaVersion(jbr))) return jbr;
  }

  // 4. Common JDK install directories
  const jdkRoots: string[] = [];
  if (isWindows()) {
    jdkRoots.push(
      path.join(process.env.ProgramFiles || 'C:\\Program Files', 'Java'),
      path.join(process.env.ProgramFiles || 'C:\\Program Files', 'Eclipse Adoptium'),
      path.join(process.env.ProgramFiles || 'C:\\Program Files', 'Amazon Corretto'),
      path.join(os.homedir(), 'scoop', 'apps'),
      path.join(process.env.LOCALAPPDATA || '', 'Programs', 'Eclipse Adoptium'),
    );
  } else if (process.platform === 'darwin') {
    jdkRoots.push(
      '/Library/Java/JavaVirtualMachines',
      path.join(os.homedir(), 'Library', 'Java', 'JavaVirtualMachines'),
    );
  } else {
    jdkRoots.push('/usr/lib/jvm', path.join(os.homedir(), '.sdkman', 'candidates', 'java'));
  }

  for (const root of jdkRoots) {
    if (!existsSync(root)) continue;
    try {
      for (const entry of readdirSync(root, { withFileTypes: true })) {
        if (!entry.isDirectory()) continue;
        // scoop uses "<name>/current" layout; others use direct JDK dirs
        const jdkHome =
          entry.name === 'current' || entry.name.includes('jdk')
            ? path.join(root, entry.name, 'current')
            : path.join(root, entry.name);
        // For macOS .jdk dirs, the actual home is Contents/Home
        const macHome = path.join(jdkHome, 'Contents', 'Home');
        const candidates = [macHome, jdkHome];
        for (const candidate of candidates) {
          // biome-ignore lint/performance/noAwaitInLoops: sequential search returns first match
          if (existsSync(candidate) && (await checkJavaVersion(candidate))) {
            return candidate;
          }
        }
      }
    } catch {
      // ignore permission errors etc.
    }
  }

  return null;
}

/**
 * Resolves the JAVA_HOME for the `java` found in PATH, if it's Java 17+.
 * Uses `where` (Windows) / `which` (Unix) to find the actual binary path,
 * then walks up to the JDK root (bin/java -> ../).
 */
async function resolveJavaHomeFromPath(): Promise<string | null> {
  if (!(await checkJavaVersion(null))) return null;
  try {
    const tool = isWindows() ? 'where' : 'which';
    // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
    const result = await execa(tool, ['java'], { reject: false, windowsHide: true });
    const lines = String(result.stdout || '')
      .split(SPLIT_CRLF_RE)
      .map((l) => l.trim())
      .filter(Boolean);
    if (lines.length === 0) return null;
    // Take the first match (highest priority in PATH)
    const javaPath = lines[0];
    // java.exe is at <java_home>/bin/java[.exe] → JAVA_HOME = dirname(dirname(javaPath))
    const binDir = path.dirname(javaPath);
    const homeDir = path.dirname(binDir);
    // Verify it has bin/java
    const expected = path.join(homeDir, 'bin', isWindows() ? 'java.exe' : 'java');
    if (existsSync(expected)) return homeDir;
    return null;
  } catch {
    return null;
  }
}

/** Runs a cmdline-tool `.bat`/binary hidden (no console flash on Windows) via execa. */
async function runCmdlineTool(
  toolPath: string,
  args: string[],
  options: { input?: string; sdkRoot?: string } = {},
): Promise<{ exitCode: number | undefined; stdout: string; stderr: string }> {
  // avdmanager/sdkmanager require JDK 17+. Find a suitable Java installation
  // and set JAVA_HOME explicitly — .bat launcher scripts on Windows may
  // resolve `java.exe` differently than Node (e.g. scoop shims), so we can't
  // rely on PATH alone even if `java -version` shows 17+ in Node.
  const javaHome = await findJava17Plus(options.sdkRoot || '');
  const env = { ...process.env };
  if (javaHome) {
    env.JAVA_HOME = javaHome;
  } else {
    // No Java 17+ found; unset JAVA_HOME and skip the version check so the
    // launcher script's own error message is shown.
    env.JAVA_HOME = undefined;
    env.SKIP_JDK_VERSION_CHECK = '1';
  }

  // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
  const result = await execa(toolPath, args, {
    reject: false,
    windowsHide: true,
    env,
    input: options.input,
  });

  return {
    exitCode: result.exitCode,
    stdout: String(result.stdout || ''),
    stderr: String(result.stderr || ''),
  };
}

/** Parses the block-based output of `avdmanager list avd` into structured entries. */
function parseAvdList(output: string): EmulatorAvd[] {
  const avds: EmulatorAvd[] = [];
  const blocks = output.split(AVD_BLOCK_SEPARATOR_RE);

  for (const block of blocks) {
    const nameMatch = block.match(AVD_NAME_RE);
    if (!nameMatch) continue;

    const pathMatch = block.match(AVD_PATH_RE);
    const targetMatch = block.match(AVD_TARGET_RE);
    const basedMatch = block.match(AVD_BASED_ON_RE);
    const tagAbiMatch = block.match(AVD_TAG_ABI_RE);

    avds.push({
      name: nameMatch[1].trim(),
      path: pathMatch ? pathMatch[1].trim() : null,
      target: targetMatch ? targetMatch[1].trim() : null,
      based: basedMatch ? basedMatch[1].trim() : null,
      tagAbi: tagAbiMatch ? tagAbiMatch[1].trim() : null,
      running: false,
      serial: null,
    });
  }

  return avds;
}

/** Lists ADB targets (serial + state) via `adb devices`. */
async function listAdbTargets(adbExecutable: string): Promise<{ serial: string; state: string }[]> {
  // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
  const result = await execa(adbExecutable, ['devices'], { reject: false, windowsHide: true });
  return String(result.stdout || '')
    .split(SPLIT_CRLF_RE)
    .slice(1)
    .map((line) => line.trim())
    .filter((line) => line.length > 0 && !line.startsWith('*'))
    .map((line) => {
      const [serial, state] = line.split(WHITESPACE_SPLIT_RE);
      return { serial, state };
    })
    .filter((entry): entry is { serial: string; state: string } => Boolean(entry.serial));
}

/** Identifies which AVD a running emulator serial corresponds to via `adb emu avd name`. */
async function getRunningAvdName(adbExecutable: string, serial: string): Promise<string | null> {
  // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
  const result = await execa(adbExecutable, ['-s', serial, 'emu', 'avd', 'name'], {
    reject: false,
    windowsHide: true,
  });
  if (result.exitCode !== 0) return null;
  const firstLine = String(result.stdout || '')
    .split(SPLIT_CRLF_RE)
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
      'Could not locate an Android SDK (checked ANDROID_SDK_ROOT, ANDROID_HOME, and common install paths).',
    );
  }

  const avdManagerPath = findCmdlineTool(sdkRoot, 'avdmanager');
  if (!avdManagerPath) {
    throw new Error(
      `Android SDK found at "${sdkRoot}" but "avdmanager" was not found. ` +
        'Install cmdline-tools via Android Studio > SDK Manager > SDK Tools.',
    );
  }

  const result = await runCmdlineTool(avdManagerPath, ['list', 'avd'], { sdkRoot });
  if (result.exitCode !== 0) {
    const stderr = result.stderr.trim();
    const detail =
      stderr || result.stdout.trim() || `avdmanager exited with code ${result.exitCode}`;
    throw new Error(`Failed to list AVDs: ${detail}`);
  }
  const avds = parseAvdList(result.stdout);

  const emulatorTargets = (await listAdbTargets(adbExecutable)).filter(
    (target) => target.state === 'device' && EMULATOR_SERIAL_RE.test(target.serial),
  );

  const runningNames = new Map<string, string>();
  const avdNameResults = await Promise.all(
    emulatorTargets.map(async (target) => ({
      serial: target.serial,
      avdName: await getRunningAvdName(adbExecutable, target.serial),
    })),
  );
  for (const { serial, avdName } of avdNameResults) {
    if (avdName) runningNames.set(avdName, serial);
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

  const result = await runCmdlineTool(avdManagerPath, ['move', 'avd', '-n', name, '-r', newName], {
    sdkRoot,
  });
  if (result.exitCode !== 0) {
    throw new Error(
      result.stderr.trim() ||
        result.stdout.trim() ||
        `avdmanager move failed (exit ${result.exitCode}).`,
    );
  }
}

/** Deletes an AVD via `avdmanager delete avd -n <name>`. */
export async function deleteAvd(name: string): Promise<void> {
  const sdkRoot = findAndroidSdkRoot();
  if (!sdkRoot) throw new Error('Could not locate an Android SDK.');
  const avdManagerPath = findCmdlineTool(sdkRoot, 'avdmanager');
  if (!avdManagerPath) throw new Error('avdmanager not found in the Android SDK.');

  const result = await runCmdlineTool(avdManagerPath, ['delete', 'avd', '-n', name], { sdkRoot });
  if (result.exitCode !== 0) {
    throw new Error(
      result.stderr.trim() ||
        result.stdout.trim() ||
        `avdmanager delete failed (exit ${result.exitCode}).`,
    );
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

  const args = [
    '-avd',
    name,
    '-no-window',
    '-no-audio',
    '-no-boot-anim',
    '-gpu',
    'swiftshader_indirect',
  ];

  const subprocess = execa(emulatorPath, args, {
    detached: !isWindows(),
    windowsHide: true,
    stdio: 'ignore',
    cleanup: false,
  });
  subprocess.unref();
}

/** Stops a running emulator instance via `adb -s <serial> emu kill`. */
export async function stopAvd(adbExecutable: string, serial: string): Promise<void> {
  // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
  const result = await execa(adbExecutable, ['-s', serial, 'emu', 'kill'], {
    reject: false,
    windowsHide: true,
  });
  if (result.exitCode !== 0) {
    throw new Error(
      result.stderr.trim() || result.stdout.trim() || `Failed to stop emulator "${serial}".`,
    );
  }
}

/** A downloadable system image as reported by `sdkmanager --list`. */
export interface SystemImage {
  /** Full package path (e.g. "system-images;android-35;google_apis;x86_64"). */
  path: string;
  /** Android API level (e.g. 35). */
  apiLevel: number;
  /** Display label (e.g. "Android 15.0"). */
  label: string;
  /** Whether the image is already installed locally. */
  installed: boolean;
}

const SYSIMG_LINE_RE = /^(system-images;android-(\d+);([^;]+);([^;\s]+))\s+(.+)$/;

/** Parses `sdkmanager --list` output into installed paths + available images. */
function parseSystemImageList(output: string): {
  installedPaths: Set<string>;
  available: SystemImage[];
} {
  const installedPaths = new Set<string>();
  const available: SystemImage[] = [];

  const lines = output.split(SPLIT_CRLF_RE);
  let inInstalled = false;
  let inAvailable = false;

  for (const line of lines) {
    if (INSTALLED_PACKAGES_RE.test(line)) {
      inInstalled = true;
      inAvailable = false;
      continue;
    }
    if (AVAILABLE_PACKAGES_RE.test(line)) {
      inInstalled = false;
      inAvailable = true;
      continue;
    }
    if (AVAILABLE_UPDATES_RE.test(line) || DONE_RE.test(line.trim())) {
      inInstalled = false;
      inAvailable = false;
      continue;
    }

    const match = line.match(SYSIMG_LINE_RE);
    if (!match) continue;

    const [, fullPath, apiStr, , , label] = match;
    const apiLevel = parseInt(apiStr, 10);
    const img: SystemImage = {
      path: fullPath,
      apiLevel,
      label: label.trim(),
      installed: false,
    };

    if (inInstalled) {
      installedPaths.add(fullPath);
    } else if (inAvailable) {
      available.push(img);
    }
  }

  // Mark installed images
  for (const img of available) {
    if (installedPaths.has(img.path)) {
      img.installed = true;
    }
  }

  // Also add installed-only images (not in available list)
  for (const installedPath of installedPaths) {
    if (!available.some((a) => a.path === installedPath)) {
      const m = installedPath.match(SYSIMG_LINE_RE);
      if (m) {
        available.push({
          path: m[1],
          apiLevel: parseInt(m[2], 10),
          label: 'Installed',
          installed: true,
        });
      }
    }
  }

  // Sort: installed first, then by API level descending
  available.sort((a, b) => {
    if (a.installed !== b.installed) return a.installed ? -1 : 1;
    return b.apiLevel - a.apiLevel;
  });

  return { installedPaths, available };
}

/** Lists available system images via `sdkmanager --list`. */
export async function listSystemImages(): Promise<SystemImage[]> {
  const sdkRoot = findAndroidSdkRoot();
  if (!sdkRoot) {
    throw new Error(
      'Could not locate an Android SDK (checked ANDROID_SDK_ROOT, ANDROID_HOME, and common install paths).',
    );
  }

  const sdkManagerPath = findCmdlineTool(sdkRoot, 'sdkmanager');
  if (!sdkManagerPath) {
    throw new Error(
      `Android SDK found at "${sdkRoot}" but "sdkmanager" was not found. ` +
        'Install cmdline-tools via Android Studio > SDK Manager > SDK Tools.',
    );
  }

  const result = await runCmdlineTool(sdkManagerPath, ['--list'], { sdkRoot });
  if (result.exitCode !== 0) {
    const detail =
      result.stderr.trim() ||
      result.stdout.trim() ||
      `sdkmanager exited with code ${result.exitCode}`;
    throw new Error(`Failed to list system images: ${detail}`);
  }

  const { available } = parseSystemImageList(result.stdout);
  return available;
}

/**
 * Installs a system image via `sdkmanager <package>`.
 * This can take several minutes to download.
 */
export async function installSystemImage(imagePath: string): Promise<void> {
  const sdkRoot = findAndroidSdkRoot();
  if (!sdkRoot) throw new Error('Could not locate an Android SDK.');
  const sdkManagerPath = findCmdlineTool(sdkRoot, 'sdkmanager');
  if (!sdkManagerPath) throw new Error('sdkmanager not found in the Android SDK.');

  const result = await runCmdlineTool(sdkManagerPath, [imagePath], { sdkRoot });
  if (result.exitCode !== 0) {
    throw new Error(
      result.stderr.trim() ||
        result.stdout.trim() ||
        `sdkmanager install failed (exit ${result.exitCode}).`,
    );
  }
}

/**
 * Creates a new AVD via `avdmanager create avd -n <name> -k <package> [-d <device>]`.
 * The system image package must already be installed (use installSystemImage first).
 *
 * @param name - AVD name (must be unique, only letters/digits/_/-/.)
 * @param imagePath - System image package path (e.g. "system-images;android-35;google_apis;x86_64")
 * @param device - Optional device profile (e.g. "pixel_7"), defaults to "pixel_6"
 */
export async function createAvd(
  name: string,
  imagePath: string,
  device = 'pixel_6',
): Promise<void> {
  const sdkRoot = findAndroidSdkRoot();
  if (!sdkRoot) throw new Error('Could not locate an Android SDK.');
  const avdManagerPath = findCmdlineTool(sdkRoot, 'avdmanager');
  if (!avdManagerPath) throw new Error('avdmanager not found in the Android SDK.');

  // avdmanager create avd prompts "Do you wish to create a custom hardware profile? [no]"
  // We pipe "no\n" to stdin to answer automatically.
  const result = await runCmdlineTool(
    avdManagerPath,
    ['create', 'avd', '-n', name, '-k', imagePath, '-d', device],
    { sdkRoot, input: 'no\n' },
  );
  if (result.exitCode !== 0) {
    throw new Error(
      result.stderr.trim() ||
        result.stdout.trim() ||
        `avdmanager create failed (exit ${result.exitCode}).`,
    );
  }
}

/** Lists available device profiles via `avdmanager list device`. */
export async function listDevices(): Promise<string[]> {
  const sdkRoot = findAndroidSdkRoot();
  if (!sdkRoot) throw new Error('Could not locate an Android SDK.');
  const avdManagerPath = findCmdlineTool(sdkRoot, 'avdmanager');
  if (!avdManagerPath) throw new Error('avdmanager not found in the Android SDK.');

  const result = await runCmdlineTool(avdManagerPath, ['list', 'device'], { sdkRoot });
  if (result.exitCode !== 0) {
    throw new Error(
      result.stderr.trim() ||
        result.stdout.trim() ||
        `avdmanager list device failed (exit ${result.exitCode}).`,
    );
  }

  // Parse device names — they appear as lines starting with "Name: " or id lines
  // avdmanager list device output format: each device has "id: <N> or Name: <name>"
  const devices: string[] = [];
  const lines = result.stdout.split(SPLIT_CRLF_RE);
  for (const line of lines) {
    const trimmed = line.trim();
    // Device entries look like: "id: 1 or \"pixel_7\""
    const match = trimmed.match(DEVICE_ID_RE);
    if (match) {
      devices.push(match[1]);
    }
  }

  // Filter to common device profiles for cleaner UX
  const common = [
    'pixel_6',
    'pixel_7',
    'pixel_7_pro',
    'pixel_8',
    'pixel_8_pro',
    'pixel_fold',
    'nexus_10',
  ];
  const filtered = devices.filter((d) => common.includes(d));
  return filtered.length > 0 ? filtered : devices.slice(0, 20);
}
