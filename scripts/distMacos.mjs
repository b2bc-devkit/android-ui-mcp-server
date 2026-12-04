#!/usr/bin/env node
/**
 * Build the macOS release artifact for the Homebrew formula:
 *   release/Android-UI-MCP-Server-<version>-macos-universal.tar.gz
 *
 * The tarball contains the two bare universal binaries, flat at the root:
 *   - android-ui-mcp-server  (tray app / MCP host)
 *   - android-mcp-proxy      (stdio↔TCP bridge spawned by AI clients)
 *
 * Distribution deliberately ships bare binaries instead of an .app bundle:
 * Homebrew only propagates quarantine attributes for casks, not formulas,
 * so formula-installed binaries run without Gatekeeper prompts or the
 * silent dyld hang that quarantined executables hit when exec'd directly.
 * Everything the app needs at runtime (tray icon, docs, README) is embedded
 * in the binary at compile time, so the bundle was only packaging shell.
 */
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const RELEASE_DIR = path.join(ROOT, 'release');
const APP_NAME = 'android-ui-mcp-server';
const PROXY_NAME = 'android-mcp-proxy';
const TARGETS = ['aarch64-apple-darwin', 'x86_64-apple-darwin'];

function run(command, args, cwd = ROOT) {
  const result = spawnSync(command, args, { cwd, stdio: 'inherit', shell: false });
  if (result.status !== 0) {
    throw new Error(`${command} ${args.join(' ')} exited with ${result.status}`);
  }
}

function assertFile(file, message) {
  if (!existsSync(file) || !statSync(file).isFile()) {
    throw new Error(`${message}: ${file}`);
  }
}

function version() {
  return JSON.parse(readFileSync(path.join(ROOT, 'package.json'), 'utf8')).version;
}

/// Build `cargoPackage` for both macOS targets and lipo the binaries into a
/// single universal executable at `outPath`.
function buildUniversalBinary(cargoPackage, binName, outPath) {
  const slices = TARGETS.map((target) => {
    run('cargo', ['build', '--release', '-p', cargoPackage, '--target', target]);
    const slice = path.join(ROOT, 'target', target, 'release', binName);
    assertFile(slice, `${binName} missing for ${target}`);
    return slice;
  });
  run('lipo', ['-create', '-output', outPath, ...slices]);
  run('chmod', ['755', outPath]);
}

function main() {
  if (process.platform !== 'darwin') {
    throw new Error('[dist:macos] The macOS release build must run on macOS.');
  }

  // frontendDist is embedded at compile time, so the UI bundle must exist
  // before cargo compiles the app crate (cargo tauri build used to chain
  // this via beforeBuildCommand).
  run('npm', ['run', 'build:ui']);

  const staged = path.join(RELEASE_DIR, '.macos-staging');
  rmSync(staged, { recursive: true, force: true });
  mkdirSync(staged, { recursive: true });

  for (const [pkg, bin] of [
    ['android-ui-mcp-server-app', APP_NAME],
    ['android-mcp-proxy', PROXY_NAME],
  ]) {
    buildUniversalBinary(pkg, bin, path.join(staged, bin));
  }

  mkdirSync(RELEASE_DIR, { recursive: true });
  const asset = path.join(RELEASE_DIR, `Android-UI-MCP-Server-${version()}-macos-universal.tar.gz`);
  rmSync(asset, { force: true });
  run('tar', ['-czf', asset, APP_NAME, PROXY_NAME], staged);
  rmSync(staged, { recursive: true, force: true });

  const sizeMb = statSync(asset).size / 1024 / 1024;
  console.log(`[dist:macos] created ${asset} (${sizeMb.toFixed(1)} MB)`);
}

try {
  main();
} catch (error) {
  console.error(error instanceof Error ? error.message : error);
  process.exit(1);
}
