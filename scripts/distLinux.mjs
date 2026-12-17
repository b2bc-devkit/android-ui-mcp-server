#!/usr/bin/env node
/**
 * Build the Linux release artifact for the Homebrew formula:
 *   release/Android-UI-MCP-Server-<version>-linux-x64.tar.gz
 *
 * The tarball contains the two bare x86_64 binaries, flat at the root:
 *   - android-ui-mcp-server  (tray app / MCP host)
 *   - android-mcp-proxy      (stdio↔TCP bridge spawned by AI clients)
 *
 * The layout mirrors the macOS tarball: Homebrew formula installs are
 * portable-layout, so both binaries land side by side in the versioned
 * Cellar, which is exactly what the app's `proxy_command_next_to_exe`
 * resolution expects. Everything the app needs at runtime (tray icon,
 * docs, README) is embedded at compile time.
 *
 * The binary dynamically links the system GTK/WebKit libraries
 * (libwebkit2gtk-4.1, libayatana-appindicator3) — the formula caveats
 * document the distro packages providing them. Building on the oldest
 * supported glibc baseline is the runner's job (ubuntu-latest in CI).
 */
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, copyFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const RELEASE_DIR = path.join(ROOT, 'release');
const APP_NAME = 'android-ui-mcp-server';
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

function main() {
  if (process.platform !== 'linux') {
    throw new Error('[dist:linux] The Linux release build must run on Linux.');
  }

  // Tool docs and frontendDist are embedded at compile time, so both must be
  // regenerated before cargo compiles the app crate.
  run('npm', ['run', 'tool-docs']);
  run('npm', ['run', 'build:ui']);

  run('cargo', ['build', '--release', '-p', 'android-ui-mcp-server-app']);
  run('cargo', ['build', '--release', '-p', 'android-mcp-proxy']);

  const staged = path.join(RELEASE_DIR, '.linux-staging');
  rmSync(staged, { recursive: true, force: true });
  mkdirSync(staged, { recursive: true });
  for (const bin of [APP_NAME, PROXY_NAME]) {
    const built = path.join(ROOT, 'target', 'release', bin);
    assertFile(built, `${bin} missing`);
    copyFileSync(built, path.join(staged, bin));
  }

  mkdirSync(RELEASE_DIR, { recursive: true });
  const asset = path.join(RELEASE_DIR, `Android-UI-MCP-Server-${version()}-linux-x64.tar.gz`);
  rmSync(asset, { force: true });
  run('tar', ['-czf', asset, APP_NAME, PROXY_NAME], staged);
  rmSync(staged, { recursive: true, force: true });

  const sizeMb = statSync(asset).size / 1024 / 1024;
  console.log(`[dist:linux] created ${asset} (${sizeMb.toFixed(1)} MB)`);
}

try {
  main();
} catch (error) {
  console.error(error instanceof Error ? error.message : error);
  process.exit(1);
}
