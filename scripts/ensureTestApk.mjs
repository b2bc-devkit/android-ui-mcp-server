/**
 * Builds (and caches) a minimal, real, installable/launchable Android APK
 * used exclusively by scripts/testAgent.mjs to exercise "destructive" and
 * app-scoped tools (adb_install, adb_clearAppData, adb_uninstall,
 * adb_setPermission, ui_grantPermission, adb_getAppInfo, adb_getPermissions,
 * adb_getMemoryUsage, adb_run_as_shell, adb_hot_reload, adb_startActivity,
 * ui_launchApp, ...) for real, WITHOUT ever touching a real user-installed
 * app - and, importantly, a real WebView hosting real interactive DOM
 * elements and a small real React app, so every `pw_*` (Playwright/Chrome
 * DevTools) tool has something genuine to act on too.
 *
 * The app has one launcher Activity (TestActivity) that just hosts a
 * full-screen WebView with JS + remote debugging enabled, loading a bundled
 * local HTML page (assets/index.html) - no network access needed at runtime.
 * It also declares a couple of dangerous runtime permissions and
 * android:debuggable="true" so adb_setPermission/ui_grantPermission/
 * adb_run_as_shell have something real to work with.
 *
 * Building it requires an Android SDK with build-tools (aapt2, d8, zipalign,
 * apksigner) and at least one platform's android.jar - both auto-installed
 * via sdkmanager if missing, same as scripts/ensureEmulator.mjs does for the
 * emulator system image. A JDK (javac/jar/keytool) is also required - the
 * same prerequisite `npm run test:emulator` already has for
 * avdmanager/sdkmanager.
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

const TEST_APK_PACKAGE = process.env.MCP_TEST_APK_PACKAGE || 'com.mcp.testagent.dummy';
export const TEST_APK_ACTIVITY = 'TestActivity';
const TEST_APK_LABEL = 'MCP Test Agent Dummy';
const BUILD_TOOLS_FALLBACK_VERSION = '35.0.0';
const PLATFORM_FALLBACK = 'android-34';

// React version pinned deliberately at 17.x: its UMD build still ships the
// classic synchronous ReactDOM.render() API and stamps the root DOM node
// with a `data-reactroot` attribute, which is exactly what this project's
// pw_health_check/pw_getReactTree preflight look for (see
// src/tools/pw/playwright.ts) - React 18 dropped both.
const REACT_VERSION = '17.0.2';
const REACT_CDN_BASE = 'https://unpkg.com';

const CACHE_DIR = path.join(os.tmpdir(), 'mcp-test-agent-apk-cache');
const VENDOR_DIR = path.join(CACHE_DIR, 'vendor');
const KEYSTORE_PATH = path.join(CACHE_DIR, 'debug.keystore');
const OUTPUT_APK_PATH = path.join(CACHE_DIR, `${TEST_APK_PACKAGE}.apk`);
const BUILD_MARKER_PATH = path.join(CACHE_DIR, 'built-with-version.txt');
// Bump this whenever the manifest/Java/HTML content below changes, so
// previously-cached APKs (keyed only on package name before) get rebuilt.
const APK_CONTENT_VERSION = 'webview-react-v1';

function ensureCacheDir() {
  mkdirSync(CACHE_DIR, { recursive: true });
  mkdirSync(VENDOR_DIR, { recursive: true });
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

function findJdkTool(name) {
  const javaHome = process.env.JAVA_HOME;
  const exeName = isWindows() ? `${name}.exe` : name;
  const candidates = [
    javaHome ? path.join(javaHome, 'bin', exeName) : null,
    exeName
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
    .filter((name) => existsSync(path.join(base, name, isWindows() ? 'aapt2.exe' : 'aapt2'))
      && existsSync(path.join(base, name, isWindows() ? 'd8.bat' : 'd8')))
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

async function ensureReactVendorFile(fileName, url) {
  const dest = path.join(VENDOR_DIR, fileName);
  if (existsSync(dest)) return dest;

  console.log(`[INFO] Downloading ${url} (cached for future runs)...`);
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`Failed to download ${url}: HTTP ${response.status}`);
  }
  const text = await response.text();
  writeFileSync(dest, text, 'utf8');
  return dest;
}

/** Downloads (once) and caches the React 17 UMD production bundles used by assets/index.html. */
async function ensureReactVendorFiles() {
  await ensureReactVendorFile('react.production.min.js', `${REACT_CDN_BASE}/react@${REACT_VERSION}/umd/react.production.min.js`);
  await ensureReactVendorFile('react-dom.production.min.js', `${REACT_CDN_BASE}/react-dom@${REACT_VERSION}/umd/react-dom.production.min.js`);
}

function writeManifest(manifestPath) {
  const manifest = `<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="${TEST_APK_PACKAGE}"
    android:versionCode="1"
    android:versionName="1.0">
    <uses-sdk android:minSdkVersion="24" android:targetSdkVersion="34" />
    <uses-permission android:name="android.permission.CAMERA" />
    <uses-permission android:name="android.permission.RECORD_AUDIO" />
    <application
        android:label="${TEST_APK_LABEL}"
        android:debuggable="true"
        android:usesCleartextTraffic="false"
        android:allowBackup="false">
        <activity android:name=".${TEST_APK_ACTIVITY}" android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>
`;
  writeFileSync(manifestPath, manifest, 'utf8');
}

function writeJavaSource(srcDir) {
  const pkgDir = path.join(srcDir, ...TEST_APK_PACKAGE.split('.'));
  mkdirSync(pkgDir, { recursive: true });

  const source = `package ${TEST_APK_PACKAGE};

import android.app.Activity;
import android.os.Bundle;
import android.webkit.WebSettings;
import android.webkit.WebView;

/**
 * Minimal launcher Activity for the MCP test agent's disposable test app:
 * a full-screen WebView (JS + remote debugging enabled) loading a bundled
 * local HTML page with real DOM elements and a small real React app, so
 * every ui_webview/pw_* tool has something genuine to act on.
 */
public class ${TEST_APK_ACTIVITY} extends Activity {
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        WebView.setWebContentsDebuggingEnabled(true);

        WebView webView = new WebView(this);
        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        setContentView(webView);
        webView.loadUrl("file:///android_asset/index.html");
    }
}
`;
  writeFileSync(path.join(pkgDir, `${TEST_APK_ACTIVITY}.java`), source, 'utf8');
}

function writeHtmlAsset(assetsDir, reactJs, reactDomJs) {
  const html = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>MCP Test WebView</title>
<style>
  body { font-family: sans-serif; margin: 0; padding: 16px; }
  #scroll-spacer { height: 3000px; }
</style>
<script>
  // Minimal stand-in for the real React DevTools extension's global hook.
  // React checks for window.__REACT_DEVTOOLS_GLOBAL_HOOK__ at load time and,
  // if present, calls hook.inject(rendererInterface) to register itself -
  // this project's pw_getReactTree/pw_health_check/etc. gate on that same
  // hook (renderers.size >= 1) to detect "is React really mounted here".
  (function () {
    var renderers = new Map();
    var nextId = 0;
    window.__REACT_DEVTOOLS_GLOBAL_HOOK__ = {
      renderers: renderers,
      supportsFiber: true,
      inject: function (renderer) {
        var id = ++nextId;
        renderers.set(id, renderer);
        return id;
      },
      onCommitFiberRoot: function () {},
      onCommitFiberUnmount: function () {},
      onScheduleFiberRoot: function () {}
    };
  })();
  console.log('MCP test webview loaded');
</script>
<script src="${reactJs}"></script>
<script src="${reactDomJs}"></script>
</head>
<body>
  <h1 id="native-text">Hello from MCP Test WebView</h1>

  <div id="native-section">
    <input id="native-input" type="text" placeholder="type here" />
    <button id="native-button" onclick="document.getElementById('native-text').textContent = 'Clicked!';">Click Me</button>
    <ul id="native-list">
      <li class="item">Item 1</li>
      <li class="item">Item 2</li>
      <li class="item">Item 3</li>
    </ul>
  </div>

  <div id="root"></div>

  <div id="scroll-spacer"></div>
  <div id="scroll-target">Scroll target reached</div>

  <script>
    var e = React.createElement;

    function ControlledInput() {
      var pair = React.useState('');
      var value = pair[0], setValue = pair[1];
      return e('input', {
        id: 'react-input',
        value: value,
        onChange: function (event) { setValue(event.target.value); }
      });
    }

    function Counter() {
      var pair = React.useState(0);
      var count = pair[0], setCount = pair[1];
      return e('div', { id: 'react-counter' },
        e('span', { id: 'react-count-value' }, 'Count: ' + count),
        e('button', {
          id: 'react-increment-button',
          onClick: function () { setCount(count + 1); }
        }, 'Increment'),
        e(ControlledInput, null)
      );
    }

    ReactDOM.render(e(Counter, null), document.getElementById('root'));
  </script>
</body>
</html>
`;
  writeFileSync(path.join(assetsDir, 'index.html'), html, 'utf8');
}

/**
 * Builds (or reuses a cached) signed APK for TEST_APK_PACKAGE - a real
 * WebView+React app, not just an installable stub - and returns its local
 * filesystem path. Throws with a clear, actionable message if the required
 * SDK tooling (build-tools/platforms/JDK) can't be found or auto-installed.
 */
export async function ensureTestApk() {
  ensureCacheDir();

  if (existsSync(OUTPUT_APK_PATH) && existsSync(BUILD_MARKER_PATH)) {
    const marker = readFileSync(BUILD_MARKER_PATH, 'utf8').trim();
    if (marker === `${TEST_APK_PACKAGE}:${APK_CONTENT_VERSION}`) {
      return { apkPath: OUTPUT_APK_PATH, packageName: TEST_APK_PACKAGE, activity: TEST_APK_ACTIVITY };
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
    throw new Error(`No Android build-tools with aapt2+d8 found (and auto-install failed) under "${path.join(sdkRoot, 'build-tools')}".`);
  }
  if (!androidJar) {
    throw new Error(`No Android platform android.jar found (and auto-install failed) under "${path.join(sdkRoot, 'platforms')}".`);
  }

  const javac = findJdkTool('javac');
  const jarTool = findJdkTool('jar');
  if (!javac || !jarTool) {
    throw new Error('Could not find "javac"/"jar" (part of the JDK). Install a JDK and/or set JAVA_HOME, then retry.');
  }

  const exe = (name) => path.join(buildToolsDir, isWindows() ? `${name}.exe` : name);
  const bat = (name) => path.join(buildToolsDir, isWindows() ? `${name}.bat` : name);

  ensureDebugKeystore();
  await ensureReactVendorFiles();

  const buildDir = path.join(CACHE_DIR, 'build');
  rmSync(buildDir, { recursive: true, force: true });
  mkdirSync(buildDir, { recursive: true });

  const manifestPath = path.join(buildDir, 'AndroidManifest.xml');
  const srcDir = path.join(buildDir, 'src');
  const assetsDir = path.join(buildDir, 'assets');
  const classesDir = path.join(buildDir, 'classes');
  const dexDir = path.join(buildDir, 'dex');
  mkdirSync(assetsDir, { recursive: true });
  mkdirSync(classesDir, { recursive: true });
  mkdirSync(dexDir, { recursive: true });

  writeManifest(manifestPath);
  writeJavaSource(srcDir);
  writeHtmlAsset(assetsDir, 'react.production.min.js', 'react-dom.production.min.js');
  writeFileSync(path.join(assetsDir, 'react.production.min.js'), readFileSync(path.join(VENDOR_DIR, 'react.production.min.js')));
  writeFileSync(path.join(assetsDir, 'react-dom.production.min.js'), readFileSync(path.join(VENDOR_DIR, 'react-dom.production.min.js')));

  console.log(`[INFO] Building test APK (with WebView + React) for package "${TEST_APK_PACKAGE}"...`);

  const javaFile = path.join(srcDir, ...TEST_APK_PACKAGE.split('.'), `${TEST_APK_ACTIVITY}.java`);
  const compileResult = hiddenSpawnSync(javac, [
    '-source', '8',
    '-target', '8',
    '-bootclasspath', androidJar,
    '-classpath', androidJar,
    '-d', classesDir,
    javaFile
  ], { stdio: 'inherit' });
  if (compileResult.status !== 0) {
    throw new Error(`javac failed (exit code ${compileResult.status}) while compiling the test APK's Activity.`);
  }

  const classFile = path.join(classesDir, ...TEST_APK_PACKAGE.split('.'), `${TEST_APK_ACTIVITY}.class`);
  const dexResult = hiddenSpawnSync(bat('d8'), [
    '--output', dexDir,
    '--lib', androidJar,
    '--min-api', '24',
    classFile
  ], { stdio: 'inherit' });
  if (dexResult.status !== 0) {
    throw new Error(`d8 failed (exit code ${dexResult.status}) while dexing the test APK's Activity.`);
  }

  const unsignedApk = path.join(buildDir, 'unsigned.apk');
  const alignedApk = path.join(buildDir, 'aligned.apk');

  const linkResult = hiddenSpawnSync(exe('aapt2'), [
    'link',
    '-I', androidJar,
    '--manifest', manifestPath,
    '-A', assetsDir,
    '-o', unsignedApk
  ], { stdio: 'inherit' });
  if (linkResult.status !== 0) {
    throw new Error(`aapt2 link failed (exit code ${linkResult.status}) while building the test APK.`);
  }

  // aapt2 only handles resources/assets/manifest - classes.dex has to be
  // inserted into the (zip-format) APK separately, via the JDK's own `jar`
  // tool (already required above for keytool/javac).
  const dexInsertResult = hiddenSpawnSync(jarTool, ['uf', path.resolve(unsignedApk), '-C', dexDir, 'classes.dex'], { stdio: 'inherit' });
  if (dexInsertResult.status !== 0) {
    throw new Error(`"jar" failed (exit code ${dexInsertResult.status}) while inserting classes.dex into the test APK.`);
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

  writeFileSync(BUILD_MARKER_PATH, `${TEST_APK_PACKAGE}:${APK_CONTENT_VERSION}`, 'utf8');
  rmSync(buildDir, { recursive: true, force: true });

  console.log(`[INFO] Test APK ready: ${OUTPUT_APK_PATH}`);
  return { apkPath: OUTPUT_APK_PATH, packageName: TEST_APK_PACKAGE, activity: TEST_APK_ACTIVITY };
}
