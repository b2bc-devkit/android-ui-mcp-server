/**
 * Builds (and caches) a minimal, real, installable/uninstallable Android APK
 * used exclusively by scripts/testAgent.mjs to exercise "destructive"
 * package-lifecycle tools (adb_install, adb_clearAppData, adb_uninstall,
 * adb_setPermission, ui_grantPermission, adb_getAppInfo, adb_getPermissions,
 * adb_getMemoryUsage, adb_run_as_shell, ...) for real, WITHOUT ever touching
 * a real user-installed app.
 *
 * The APK has no code (android:hasCode="false") and a single, obviously
 * disposable package name (see TEST_APK_PACKAGE) - it only needs to be
 * installable and uninstallable, not runnable.
 *
 * Building it requires an Android SDK with build-tools (aapt2, zipalign,
 * apksigner) and at least one platform's android.jar - both of which are
 * auto-installed via sdkmanager if missing, same as scripts/ensureEmulator.mjs
 * does for the emulator system image. A JDK (for `keytool`, to generate a
 * throwaway debug signing key) is also required - the same prerequisite
 * `npm run test:emulator` already has for avdmanager/sdkmanager.
 */

import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {
  isWindows,
  hiddenSpawnSync,
  findAndroidSdkRoot,
  findCmdlineTool,
  downloadAndInstallCmdlineTools,
  CMDLINE_TOOLS_ENV
} from './ensureEmulator.mjs';

export const TEST_APK_PACKAGE = process.env.MCP_TEST_APK_PACKAGE || 'com.mcp.testagent.dummy';
const TEST_APK_LABEL = 'MCP Test Agent Dummy';
const BUILD_TOOLS_FALLBACK_VERSION = '35.0.0';
const PLATFORM_FALLBACK = 'android-34';

const CACHE_DIR = path.join(os.tmpdir(), 'mcp-test-agent-apk-cache');
const KEYSTORE_PATH = path.join(CACHE_DIR, 'debug.keystore');
const OUTPUT_APK_PATH = path.join(CACHE_DIR, `${TEST_APK_PACKAGE}.apk`);
const MANIFEST_MARKER_PATH = path.join(CACHE_DIR, 'built-for-package.txt');

function ensureCacheDir() {
  mkdirSync(CACHE_DIR, { recursive: true });
}

function findKeytool() {
  const javaHome = process.env.JAVA_HOME;
  const candidates = [
    javaHome ? path.join(javaHome, 'bin', isWindows() ? 'keytool.exe' : 'keytool') : null,
    isWindows() ? 'keytool.exe' : 'keytool'
  ].filter(Boolean);
  for (const candidate of candidates) {
    if (path.isAbsolute(candidate) && !existsSync(candidate)) continue;
    return candidate;
  }
  return null;
}

function ensureDebugKeystore() {
  if (existsSync(KEYSTORE_PATH)) return;

  const keytool = findKeytool();
  if (!keytool) {
    throw new Error('Could not find "keytool" (part of the JDK). Install a JDK and/or set JAVA_HOME, then retry.');
  }

  console.log('[INFO] Generating a throwaway debug keystore for signing the test APK...');
  const result = hiddenSpawnSync(keytool, [
    '-genkeypair',
    '-keystore', KEYSTORE_PATH,
    '-alias', 'mcp-test-agent',
    '-storepass', 'android',
    '-keypass', 'android',
    '-keyalg', 'RSA',
    '-keysize', '2048',
    '-validity', '10000',
    '-dname', 'CN=MCP Test Agent, OU=Test, O=Test, L=Test, S=Test, C=US'
  ], { stdio: 'inherit' });

  if (result.status !== 0) {
    throw new Error(`keytool failed to generate the debug keystore (exit code ${result.status}).`);
  }
}

function findBuildToolsDir(sdkRoot) {
  const base = path.join(sdkRoot, 'build-tools');
  if (!existsSync(base)) return null;

  const versions = readdirSync(base, { withFileTypes: true })
    .filter((e) => e.isDirectory())
    .map((e) => e.name)
    .filter((name) => existsSync(path.join(base, name, isWindows() ? 'aapt2.exe' : 'aapt2')))
    .sort((a, b) => b.localeCompare(a, undefined, { numeric: true }));

  return versions.length > 0 ? path.join(base, versions[0]) : null;
}

function findAndroidJar(sdkRoot) {
  const base = path.join(sdkRoot, 'platforms');
  if (!existsSync(base)) return null;

  const platforms = readdirSync(base, { withFileTypes: true })
    .filter((e) => e.isDirectory())
    .map((e) => e.name)
    .filter((name) => existsSync(path.join(base, name, 'android.jar')))
    .sort((a, b) => b.localeCompare(a, undefined, { numeric: true }));

  return platforms.length > 0 ? path.join(base, platforms[0], 'android.jar') : null;
}

function installSdkPackage(sdkManagerPath, packageId) {
  console.log(`[INFO] Installing "${packageId}" via sdkmanager (needed to build the test APK)...`);
  const result = hiddenSpawnSync(sdkManagerPath, [packageId], {
    stdio: ['pipe', 'inherit', 'inherit'],
    env: CMDLINE_TOOLS_ENV,
    input: `${'y\n'.repeat(20)}`
  });
  if (result.status !== 0) {
    throw new Error(`sdkmanager failed to install "${packageId}" (exit code ${result.status}).`);
  }
}

async function ensureSdkManager(sdkRoot) {
  let sdkManagerPath = findCmdlineTool(sdkRoot, 'sdkmanager');
  if (sdkManagerPath) return sdkManagerPath;
  await downloadAndInstallCmdlineTools(sdkRoot);
  sdkManagerPath = findCmdlineTool(sdkRoot, 'sdkmanager');
  if (!sdkManagerPath) {
    throw new Error('Downloaded cmdline-tools but could not find sdkmanager inside them.');
  }
  return sdkManagerPath;
}

function writeMinimalManifest(manifestPath) {
  const manifest = `<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="${TEST_APK_PACKAGE}"
    android:versionCode="1"
    android:versionName="1.0">
    <uses-sdk android:minSdkVersion="21" android:targetSdkVersion="34" />
    <application android:label="${TEST_APK_LABEL}" android:hasCode="false" />
</manifest>
`;
  writeFileSync(manifestPath, manifest, 'utf8');
}

/**
 * Builds (or reuses a cached) minimal signed APK for TEST_APK_PACKAGE and
 * returns its local filesystem path. Throws with a clear, actionable message
 * if the required SDK tooling (build-tools/platforms/JDK) can't be found or
 * auto-installed.
 */
export async function ensureTestApk() {
  ensureCacheDir();

  if (existsSync(OUTPUT_APK_PATH) && existsSync(MANIFEST_MARKER_PATH)) {
    if (readFileSync(MANIFEST_MARKER_PATH, 'utf8').trim() === TEST_APK_PACKAGE) {
      return { apkPath: OUTPUT_APK_PATH, packageName: TEST_APK_PACKAGE };
    }
  }

  const sdkRoot = findAndroidSdkRoot();
  if (!sdkRoot) {
    throw new Error(
      'Could not locate an Android SDK (checked ANDROID_SDK_ROOT, ANDROID_HOME, and common install paths); '
      + 'cannot build the test APK. Install Android Studio (or the command-line tools) or set ANDROID_SDK_ROOT.'
    );
  }

  let buildToolsDir = findBuildToolsDir(sdkRoot);
  let androidJar = findAndroidJar(sdkRoot);

  if (!buildToolsDir || !androidJar) {
    const sdkManagerPath = await ensureSdkManager(sdkRoot);
    if (!buildToolsDir) {
      installSdkPackage(sdkManagerPath, `build-tools;${BUILD_TOOLS_FALLBACK_VERSION}`);
      buildToolsDir = findBuildToolsDir(sdkRoot);
    }
    if (!androidJar) {
      installSdkPackage(sdkManagerPath, `platforms;${PLATFORM_FALLBACK}`);
      androidJar = findAndroidJar(sdkRoot);
    }
  }

  if (!buildToolsDir) {
    throw new Error(`No Android build-tools found (and auto-install failed) under "${path.join(sdkRoot, 'build-tools')}".`);
  }
  if (!androidJar) {
    throw new Error(`No Android platform android.jar found (and auto-install failed) under "${path.join(sdkRoot, 'platforms')}".`);
  }

  const exe = (name) => path.join(buildToolsDir, isWindows() ? `${name}.exe` : name);
  const bat = (name) => path.join(buildToolsDir, isWindows() ? `${name}.bat` : name);

  ensureDebugKeystore();

  const buildDir = path.join(CACHE_DIR, 'build');
  rmSync(buildDir, { recursive: true, force: true });
  mkdirSync(buildDir, { recursive: true });

  const manifestPath = path.join(buildDir, 'AndroidManifest.xml');
  writeMinimalManifest(manifestPath);

  const unsignedApk = path.join(buildDir, 'unsigned.apk');
  const alignedApk = path.join(buildDir, 'aligned.apk');

  console.log(`[INFO] Building minimal test APK for package "${TEST_APK_PACKAGE}"...`);

  const linkResult = hiddenSpawnSync(exe('aapt2'), [
    'link',
    '-I', androidJar,
    '--manifest', manifestPath,
    '-o', unsignedApk
  ], { stdio: 'inherit' });
  if (linkResult.status !== 0) {
    throw new Error(`aapt2 link failed (exit code ${linkResult.status}) while building the test APK.`);
  }

  const alignResult = hiddenSpawnSync(exe('zipalign'), ['-f', '-p', '4', unsignedApk, alignedApk], { stdio: 'inherit' });
  if (alignResult.status !== 0) {
    throw new Error(`zipalign failed (exit code ${alignResult.status}) while building the test APK.`);
  }

  const signResult = hiddenSpawnSync(bat('apksigner'), [
    'sign',
    '--ks', KEYSTORE_PATH,
    '--ks-pass', 'pass:android',
    '--key-pass', 'pass:android',
    '--out', OUTPUT_APK_PATH,
    alignedApk
  ], { stdio: 'inherit' });
  if (signResult.status !== 0) {
    throw new Error(`apksigner failed (exit code ${signResult.status}) while signing the test APK.`);
  }

  writeFileSync(MANIFEST_MARKER_PATH, TEST_APK_PACKAGE, 'utf8');
  rmSync(buildDir, { recursive: true, force: true });

  console.log(`[INFO] Test APK ready: ${OUTPUT_APK_PATH}`);
  return { apkPath: OUTPUT_APK_PATH, packageName: TEST_APK_PACKAGE };
}
