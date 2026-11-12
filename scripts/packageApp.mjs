/**
 * Package the main Tauri application and UI assets into the offline-installer
 * resource zip (`installer/src-tauri/resources/app-package.zip`).
 *
 * The installer extracts this zip into the user's chosen install directory.
 * Expected contents:
 *   - Windows: Android UI MCP Server.exe  (the main Tauri app binary)
 *   - macOS:   Android UI MCP Server.app (the full .app bundle)
 *   - ui/dist/                   (React UI static files, used as fallback by axum)
 *   - docs/ + README*.md         (embedded docs served by tools.docs)
 *
 * Usage:
 *   node scripts/packageApp.mjs [--build]
 *
 * With `--build`, the script first builds the main Tauri app in release mode.
 * On macOS that means `cargo tauri build --target universal-apple-darwin`
 * (produces the .app bundle); on Windows `cargo build --release`.
 */
import { spawn } from 'node:child_process';
import {
  createWriteStream,
  existsSync,
  mkdirSync,
  readdirSync,
  statSync,
} from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { ZipArchive } from 'archiver';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');

const IS_MACOS = process.platform === 'darwin';

const APP_EXE = path.join(ROOT, 'target', 'release', 'android-ui-mcp-server.exe');
const UI_DIST = path.join(ROOT, 'ui', 'dist');
const RESOURCES_DIR = path.join(ROOT, 'installer', 'src-tauri', 'resources');
const ZIP_PATH = path.join(RESOURCES_DIR, 'app-package.zip');
const README_FILENAME_RE = /^README(?:\.[a-z]+)?\.md$/;

export { README_FILENAME_RE };

// Candidate bundle dirs for the macOS .app, in preference order. A plain
// `cargo tauri build` (no --target) lands in target/release/bundle; targeted
// builds land under target/<triple>/release/bundle.
const MACOS_BUNDLE_DIRS = [
  'target/universal-apple-darwin/release/bundle/macos',
  'target/aarch64-apple-darwin/release/bundle/macos',
  'target/x86_64-apple-darwin/release/bundle/macos',
  'target/release/bundle/macos',
];

// Raw cargo binaries the .app bundle is produced from. A leftover .app whose
// inner binary is older than the newest raw binary is stale and must never be
// packaged — bundling only runs for `bundle.targets` matching the platform, so
// a config that skips macOS targets leaves an outdated .app behind.
const MACOS_RAW_BINARIES = [
  'target/universal-apple-darwin/release/android-ui-mcp-server',
  'target/aarch64-apple-darwin/release/android-ui-mcp-server',
  'target/x86_64-apple-darwin/release/android-ui-mcp-server',
  'target/release/android-ui-mcp-server',
];

const cliArgs = process.argv.slice(2);
const shouldBuild = cliArgs.includes('--build');

const cargoBin = path.join(os.homedir(), '.cargo', 'bin');
const cargoExe = process.env.CARGO_HOME
  ? path.join(process.env.CARGO_HOME, 'bin', 'cargo.exe')
  : path.join(cargoBin, 'cargo.exe');

function run(cmd, args, cwd) {
  return new Promise((resolve, reject) => {
    const child = spawn(cmd, args, { cwd, stdio: 'inherit' });
    child.on('error', reject);
    child.on('close', (code) => {
      if (code === 0) {
        resolve();
      } else {
        reject(new Error(`${cmd} ${args.join(' ')} exited with code ${code}`));
      }
    });
  });
}

/// Locate the built `Android UI MCP Server.app` bundle, preferring the
/// universal build. Returns the newest .app when several exist.
export function findMacosAppBundle() {
  for (const rel of MACOS_BUNDLE_DIRS) {
    const dir = path.join(ROOT, rel);
    if (!existsSync(dir)) {
      continue;
    }
    const apps = readdirSync(dir)
      .filter((name) => name.endsWith('.app'))
      .map((name) => path.join(dir, name))
      .filter((p) => statSync(p).isDirectory());
    if (apps.length === 0) {
      continue;
    }
    apps.sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs);
    return apps[0];
  }
  return null;
}

/// Executable inside a `.app` bundle (`Contents/MacOS/` holds exactly one).
function bundledBinaryPath(appBundle) {
  const macosDir = path.join(appBundle, 'Contents', 'MacOS');
  const binaries = existsSync(macosDir)
    ? readdirSync(macosDir)
        .map((name) => path.join(macosDir, name))
        .filter((p) => statSync(p).isFile())
    : [];
  return binaries.length === 1 ? binaries[0] : null;
}

/// Whether the located .app bundle is stale — its bundled binary is older
/// than the newest raw cargo binary. Such a bundle predates the latest
/// compile and packaging it would ship outdated code.
///
/// Within one `cargo tauri build` the bundled copy is written a few hundred
/// ms before the CLI's binary-patching step rewrites the raw binary in
/// place, so same-build drift is sub-second; a leftover bundle from an
/// earlier build lags by minutes or more. The 30 s tolerance separates the
/// two.
const STALE_BUNDLE_TOLERANCE_MS = 30_000;

function isAppBundleStale(appBundle) {
  const bundled = bundledBinaryPath(appBundle);
  if (!bundled) {
    // No executable inside — broken bundle, counts as stale so it rebuilds.
    return true;
  }
  const bundledMtime = statSync(bundled).mtimeMs;
  const newestRaw = MACOS_RAW_BINARIES.map((rel) => path.join(ROOT, rel))
    .filter((p) => existsSync(p))
    .map((p) => statSync(p).mtimeMs)
    .reduce((max, mtime) => Math.max(max, mtime), 0);
  return newestRaw - bundledMtime > STALE_BUNDLE_TOLERANCE_MS;
}

/// Shared zip writer: `payloads` are `[absolutePath, archiveName]` files or
/// directories to add, followed by the common ui/dist + docs + README entries.
async function writePackageZip(payloads) {
  mkdirSync(RESOURCES_DIR, { recursive: true });

  console.log('=== Packaging app for offline installer ===');
  for (const [, archiveName] of payloads) {
    console.log(`  ${archiveName}`);
  }
  console.log(`  UI:  ${UI_DIST}`);
  console.log(`  Out: ${ZIP_PATH}`);

  const output = createWriteStream(ZIP_PATH);
  const archive = new ZipArchive({ zlib: { level: 9 } });

  archive.on('warning', (err) => {
    console.warn(`Archiver warning: ${err.message}`);
  });

  const archiveDone = new Promise((resolve, reject) => {
    archive.on('error', reject);
    output.on('close', resolve);
    output.on('error', reject);
  });

  archive.pipe(output);
  for (const [src, name] of payloads) {
    const stat = statSync(src);
    if (stat.isDirectory()) {
      archive.directory(src, name);
    } else {
      archive.file(src, { name });
    }
  }
  archive.directory(UI_DIST, 'ui/dist');
  archive.directory(path.join(ROOT, 'docs'), 'docs');
  for (const file of readdirSync(ROOT).filter((name) => README_FILENAME_RE.test(name))) {
    archive.file(path.join(ROOT, file), { name: file });
  }

  await archive.finalize();
  await archiveDone;

  const size = statSync(ZIP_PATH).size;
  console.log(`\nCreated ${ZIP_PATH} (${(size / 1024 / 1024).toFixed(2)} MB)`);
}

async function mainWindows() {
  if ((shouldBuild || !existsSync(APP_EXE)) && !existsSync(cargoExe)) {
    console.error(`cargo.exe not found at: ${cargoExe}`);
    console.error('Install the Rust toolchain via https://rustup.rs/');
    process.exit(1);
  }

  if (shouldBuild || !existsSync(APP_EXE)) {
    if (shouldBuild) {
      console.log('=== Building main Tauri app (release) ===');
    } else {
      console.log(`Main app exe not found at ${APP_EXE}, building...`);
    }
    await run(cargoExe, ['build', '--release', '-p', 'android-ui-mcp-server-app'], ROOT);
  }

  if (!existsSync(APP_EXE)) {
    console.error(`Main app exe still missing after build: ${APP_EXE}`);
    process.exit(1);
  }
  if (!existsSync(UI_DIST)) {
    console.error(`UI dist not found: ${UI_DIST}. Run "npm run build:ui" first.`);
    process.exit(1);
  }

  await writePackageZip([[APP_EXE, 'Android UI MCP Server.exe']]);
}

async function mainMacos() {
  let appBundle = findMacosAppBundle();
  const stale = appBundle !== null && isAppBundleStale(appBundle);
  if (stale) {
    console.log(`Located ${appBundle} is not up to date — rebuilding.`);
  }
  if (shouldBuild || !appBundle || stale) {
    console.log('=== Building main Tauri app bundle (macOS universal) ===');
    // `cargo tauri build` also runs the app's beforeBuildCommand (build:ui).
    await run('cargo', ['tauri', 'build', '--target', 'universal-apple-darwin'], ROOT);
    appBundle = findMacosAppBundle();
  }

  if (!appBundle) {
    console.error('Android UI MCP Server.app bundle not found.');
    console.error('Run "cargo tauri build --target universal-apple-darwin" first.');
    process.exit(1);
  }
  if (!bundledBinaryPath(appBundle)) {
    console.error(
      `${appBundle} has no single executable in Contents/MacOS — refusing to package.`,
    );
    process.exit(1);
  }
  if (isAppBundleStale(appBundle)) {
    console.error(
      `${appBundle} is older than the raw cargo binary — ` +
        'the bundler did not refresh it (check bundle.targets in tauri.conf.json). ' +
        'Refusing to package a stale app.',
    );
    process.exit(1);
  }
  if (!existsSync(UI_DIST)) {
    console.error(`UI dist not found: ${UI_DIST}. Run "npm run build:ui" first.`);
    process.exit(1);
  }

  const bundleName = path.basename(appBundle);
  await writePackageZip([[appBundle, bundleName]]);
}

async function main() {
  if (IS_MACOS) {
    await mainMacos();
  } else {
    await mainWindows();
  }
}

// Run main only when invoked directly (not when imported by tests).
const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main().catch((err) => {
    console.error('Packaging failed:', err);
    process.exit(1);
  });
}
