#!/usr/bin/env node
/**
 * Build the macOS release artifact for Homebrew:
 *   release/Android-UI-MCP-Server-<version>-universal.zip
 *
 * The zip contains exactly the installable payload:
 *   - Android UI MCP Server.app  (universal Tauri app)
 *   - android-mcp-proxy          (universal stdio↔TCP bridge)
 *
 * The legacy custom installer is gone; Homebrew installs this zip directly.
 */
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const RELEASE_DIR = path.join(ROOT, 'release');
const APP_BUNDLE = path.join(
  ROOT,
  'target',
  'universal-apple-darwin',
  'release',
  'bundle',
  'macos',
  'Android UI MCP Server.app',
);
const APP_NAME = 'Android UI MCP Server.app';
const PROXY_NAME = 'android-mcp-proxy';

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

function buildUniversalProxy(workDir) {
  const arm = path.join(ROOT, 'target', 'aarch64-apple-darwin', 'release', PROXY_NAME);
  const intel = path.join(ROOT, 'target', 'x86_64-apple-darwin', 'release', PROXY_NAME);
  run('cargo', ['build', '--release', '-p', 'android-mcp-proxy', '--target', 'aarch64-apple-darwin']);
  run('cargo', ['build', '--release', '-p', 'android-mcp-proxy', '--target', 'x86_64-apple-darwin']);
  assertFile(arm, 'Apple Silicon proxy binary missing');
  assertFile(intel, 'Intel proxy binary missing');
  const universal = path.join(workDir, PROXY_NAME);
  run('lipo', ['-create', '-output', universal, arm, intel]);
  run('chmod', ['755', universal]);
  return universal;
}

function main() {
  if (process.platform !== 'darwin') {
    throw new Error('[dist:macos] The macOS release build must run on macOS.');
  }

  run('cargo', ['tauri', 'build', '--target', 'universal-apple-darwin']);
  if (!existsSync(APP_BUNDLE)) {
    throw new Error(`[dist:macos] App bundle missing: ${APP_BUNDLE}`);
  }

  const staged = path.join(RELEASE_DIR, '.macos-staging');
  rmSync(staged, { recursive: true, force: true });
  mkdirSync(staged, { recursive: true });
  const stagedApp = path.join(staged, APP_NAME);
  run('ditto', [APP_BUNDLE, stagedApp]);
  const proxy = buildUniversalProxy(staged);
  run('ditto', [proxy, path.join(stagedApp, 'Contents', 'MacOS', PROXY_NAME)]);

  const signingIdentity = process.env.APPLE_SIGNING_IDENTITY || '-';
  if (!process.env.APPLE_SIGNING_IDENTITY) {
    console.warn('[dist:macos] APPLE_SIGNING_IDENTITY not set — shipping an adhoc-signed app.');
  }
  run('codesign', ['--force', '--sign', signingIdentity, proxy]);
  run('codesign', ['--force', '--sign', signingIdentity, path.join(stagedApp, 'Contents', 'MacOS', PROXY_NAME)]);
  run('codesign', ['--force', '--deep', '--sign', signingIdentity, stagedApp]);
  run('codesign', ['--verify', '--deep', '--strict', stagedApp]);

  mkdirSync(RELEASE_DIR, { recursive: true });
  const asset = path.join(
    RELEASE_DIR,
    `Android-UI-MCP-Server-${version()}-universal.zip`,
  );
  rmSync(asset, { force: true });
  run('zip', ['-qry', asset, APP_NAME, PROXY_NAME], staged);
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
