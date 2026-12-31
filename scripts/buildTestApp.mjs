#!/usr/bin/env node
/**
 * Build the MCP test app APK used by the device end-to-end suite.
 *
 * The test app is a tiny hand-crafted Android package (no Gradle): a native
 * screen with labelled widgets plus a React WebView page, exercising every
 * MCP tool surface. The pipeline uses only the Android SDK build-tools and a
 * JDK:
 *   rolldown  — bundles react-src.jsx into assets/app.js
 *   aapt2     — compiles+links resources and generates R.java
 *   javac/jar — compiles MainActivity against android.jar
 *   d8        — dexes the classes
 *   zipalign  — aligns the merged APK
 *   apksigner — signs with the standard debug keystore
 *
 * Inputs are content-hashed into build/.inputs-hash; the build is skipped
 * when nothing changed, which keeps the device e2e suite fast and
 * deterministic.
 *
 * Requirements:
 *   - Android SDK (ANDROID_HOME / ANDROID_SDK_ROOT or the platform default)
 *     with at least one build-tools and one platforms/android-N directory
 *   - a JDK (javac/jar/keytool on JAVA_HOME/bin or PATH)
 *
 * Usage:
 *   node scripts/buildTestApp.mjs           # build if inputs changed
 *   node scripts/buildTestApp.mjs --force   # always rebuild
 */
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const appDir = path.join(repoRoot, 'e2e', 'test-app');
const buildDir = path.join(appDir, 'build');
const hashFile = path.join(buildDir, '.inputs-hash');
const outputApk = path.join(buildDir, 'mcp-test-app.apk');
const isWindows = process.platform === 'win32';
const exe = isWindows ? '.exe' : '';
const bat = isWindows ? '.bat' : '';

function fail(message) {
  console.error(`[build-test-app] ${message}`);
  process.exit(1);
}

function run(command, args, options = {}) {
  // Windows batch files (.bat/.cmd) are not executables — the kernel
  // rejects them with EINVAL unless cmd.exe interprets them.
  if (isWindows && /\.(bat|cmd)$/i.test(command)) {
    args = ['/c', command, ...args];
    command = 'cmd.exe';
  }
  try {
    execFileSync(command, args, {
      stdio: 'inherit',
      // npm .bin shims shell out to a bare `node` — make sure the node
      // running this script is always resolvable even when the caller
      // inherited a PATH without it.
      env: {
        ...process.env,
        PATH: `${path.dirname(process.execPath)}${path.delimiter}${process.env.PATH ?? ''}`,
      },
      ...options,
    });
  } catch (error) {
    fail(`command failed: ${command} ${args.join(' ')} — ${error.message}`);
  }
}

function which(binary) {
  const dirs = (process.env.PATH ?? '').split(path.delimiter);
  const names = isWindows ? [binary, `${binary}.exe`, `${binary}.bat`, `${binary}.cmd`] : [binary];
  for (const dir of dirs) {
    for (const name of names) {
      const candidate = path.join(dir, name);
      if (existsSync(candidate)) return candidate;
    }
  }
  return null;
}

function javaTool(tool) {
  const javaHome = process.env.JAVA_HOME;
  if (javaHome) {
    const candidate = path.join(javaHome, 'bin', `${tool}${exe}`);
    if (existsSync(candidate)) return candidate;
  }
  const onPath = which(`${tool}${exe}`) ?? which(tool);
  if (onPath) return onPath;
  fail(`${tool} not found — install a JDK or set JAVA_HOME`);
}

function sdkRoot() {
  const candidates = [
    process.env.ANDROID_HOME,
    process.env.ANDROID_SDK_ROOT,
    isWindows ? path.join(process.env.LOCALAPPDATA ?? '', 'Android', 'Sdk') : null,
    process.platform === 'darwin'
      ? path.join(os.homedir(), 'Library', 'Android', 'sdk')
      : path.join(os.homedir(), 'Android', 'Sdk'),
  ].filter(Boolean);
  for (const candidate of candidates) {
    if (existsSync(path.join(candidate, 'build-tools'))) return candidate;
  }
  fail(
    'Android SDK not found — set ANDROID_HOME (looked in ANDROID_HOME, ' +
      'ANDROID_SDK_ROOT and the platform default locations)',
  );
}

function newestVersionDir(parent, prefix) {
  if (!existsSync(parent)) return null;
  const entries = readdirSync(parent)
    .filter((entry) => {
      if (prefix && !entry.startsWith(prefix)) return false;
      try {
        return statSync(path.join(parent, entry)).isDirectory();
      } catch {
        return false;
      }
    })
    .toSorted((a, b) => {
      // Prefer numeric comparison so android-9 < android-10 etc.
      const numA = a.replace(/^\D+/, '');
      const numB = b.replace(/^\D+/, '');
      const cmp = numA.localeCompare(numB, undefined, { numeric: true });
      return cmp !== 0 ? cmp : a.localeCompare(b);
    });
  const latest = entries.at(-1);
  return latest ? path.join(parent, latest) : null;
}

function collectInputs() {
  const files = [];
  const walk = (dir) => {
    for (const entry of readdirSync(dir)) {
      if (entry === 'build' || entry === 'node_modules') continue;
      const full = path.join(dir, entry);
      const stat = statSync(full);
      if (stat.isDirectory()) walk(full);
      else files.push(full);
    }
  };
  walk(appDir);
  // The React runtime versions are inputs too — they decide app.js content.
  for (const pkg of ['react', 'react-dom']) {
    const manifest = path.join(repoRoot, 'node_modules', pkg, 'package.json');
    if (existsSync(manifest)) files.push(manifest);
  }
  files.push(fileURLToPath(import.meta.url));
  return files.toSorted();
}

function inputsHash() {
  const hash = createHash('sha256');
  for (const file of collectInputs()) {
    hash.update(path.relative(repoRoot, file));
    hash.update('\0');
    hash.update(readFileSync(file));
    hash.update('\0');
  }
  return hash.digest('hex');
}

function ensureDebugKeystore() {
  const keystore = path.join(os.homedir(), '.android', 'debug.keystore');
  if (existsSync(keystore)) return keystore;
  mkdirSync(path.dirname(keystore), { recursive: true });
  const keytool = javaTool('keytool');
  run(keytool, [
    '-genkeypair',
    '-v',
    '-keystore',
    keystore,
    '-storepass',
    'android',
    '-alias',
    'androiddebugkey',
    '-keypass',
    'android',
    '-keyalg',
    'RSA',
    '-keysize',
    '2048',
    '-validity',
    '10000',
    '-dname',
    'CN=Android Debug,O=Android,C=US',
  ]);
  return keystore;
}

export function buildTestApp({ force = false } = {}) {
  const hash = inputsHash();
  if (!force && existsSync(outputApk) && existsSync(hashFile)) {
    if (readFileSync(hashFile, 'utf8').trim() === hash) {
      return { apk: outputApk, rebuilt: false };
    }
  }

  const sdk = sdkRoot();
  const buildTools = newestVersionDir(path.join(sdk, 'build-tools'));
  if (!buildTools) fail(`no build-tools installation under ${sdk}`);
  const platformDir = newestVersionDir(path.join(sdk, 'platforms'), 'android-');
  if (!platformDir) fail(`no platforms/android-N installation under ${sdk}`);
  const androidJar = path.join(platformDir, 'android.jar');
  if (!existsSync(androidJar)) fail(`android.jar missing at ${androidJar}`);

  const aapt2 = path.join(buildTools, `aapt2${exe}`);
  const d8 = path.join(buildTools, `d8${bat}`);
  const zipalign = path.join(buildTools, `zipalign${exe}`);
  const apksigner = path.join(buildTools, `apksigner${bat}`);
  for (const tool of [aapt2, d8, zipalign, apksigner]) {
    if (!existsSync(tool)) fail(`build-tools binary missing: ${tool}`);
  }

  rmSync(buildDir, { recursive: true, force: true });
  mkdirSync(path.join(buildDir, 'classes'), { recursive: true });
  mkdirSync(path.join(buildDir, 'dex'), { recursive: true });
  mkdirSync(path.join(buildDir, 'gen'), { recursive: true });

  // 1. Bundle the React WebView page — rolldown is a project dev dependency.
  const rolldown = path.join(
    repoRoot,
    'node_modules',
    '.bin',
    isWindows ? 'rolldown.cmd' : 'rolldown',
  );
  if (!existsSync(rolldown)) fail('rolldown not found — run npm install first');
  run(rolldown, [
    path.join(appDir, 'react-src.jsx'),
    '--format',
    'iife',
    '--platform',
    'browser',
    '--file',
    path.join(appDir, 'assets', 'app.js'),
    '--minify',
  ]);

  // 2. Compile and link resources, generating R.java.
  run(aapt2, [
    'compile',
    '--dir',
    path.join(appDir, 'res'),
    '-o',
    path.join(buildDir, 'compiled-res.zip'),
  ]);
  run(aapt2, [
    'link',
    '-o',
    path.join(buildDir, 'base.apk'),
    '-I',
    androidJar,
    '--manifest',
    path.join(appDir, 'AndroidManifest.xml'),
    '--java',
    path.join(buildDir, 'gen'),
    '-A',
    path.join(appDir, 'assets'),
    path.join(buildDir, 'compiled-res.zip'),
  ]);

  // 3. Compile the activity and dex it.
  const javac = javaTool('javac');
  const jar = javaTool('jar');
  run(javac, [
    '-encoding',
    'UTF-8',
    '-source',
    '17',
    '-target',
    '17',
    '-cp',
    androidJar,
    '-d',
    path.join(buildDir, 'classes'),
    path.join(buildDir, 'gen', 'com', 'example', 'mcptestapp', 'R.java'),
    path.join(appDir, 'src', 'com', 'example', 'mcptestapp', 'MainActivity.java'),
  ]);
  run(jar, ['cf', path.join(buildDir, 'classes.jar'), '-C', path.join(buildDir, 'classes'), '.']);
  run(d8, [
    '--output',
    path.join(buildDir, 'dex'),
    '--lib',
    androidJar,
    path.join(buildDir, 'classes.jar'),
  ]);
  if (!existsSync(path.join(buildDir, 'dex', 'classes.dex'))) {
    fail('d8 did not produce classes.dex');
  }

  // 4. Merge the dex into the APK, align and sign.
  const merged = path.join(buildDir, 'merged.apk');
  if (isWindows) {
    run('cmd.exe', ['/c', 'copy', '/y', path.join(buildDir, 'base.apk'), merged]);
  } else {
    run('cp', [path.join(buildDir, 'base.apk'), merged]);
  }
  // jar(1) requires the working directory trick to place classes.dex at the
  // archive root — mirror the proven recipe: update from the dex directory.
  execFileSync(jar, ['uf', merged, 'classes.dex'], {
    cwd: path.join(buildDir, 'dex'),
    stdio: 'inherit',
  });
  run(zipalign, ['-f', '4', merged, path.join(buildDir, 'aligned.apk')]);
  const keystore = ensureDebugKeystore();
  run(apksigner, [
    'sign',
    '--ks',
    keystore,
    '--ks-pass',
    'pass:android',
    '--key-pass',
    'pass:android',
    '--out',
    outputApk,
    path.join(buildDir, 'aligned.apk'),
  ]);

  writeFileSync(hashFile, hash);
  return { apk: outputApk, rebuilt: true };
}

const invokedDirectly =
  process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (invokedDirectly) {
  const force = process.argv.includes('--force');
  try {
    const result = buildTestApp({ force });
    console.log(
      result.rebuilt
        ? `[build-test-app] built ${result.apk}`
        : `[build-test-app] up to date — ${result.apk}`,
    );
  } catch (error) {
    fail(error.message);
  }
}
