#!/usr/bin/env node
/**
 * Build the Windows release artifact for the Scoop bucket:
 *   release/Android-UI-MCP-Server-<version>-windows-x64.zip
 *
 * The zip contains the two bare x64 binaries, flat at the root:
 *   - android-ui-mcp-server.exe  (tray app / MCP host)
 *   - android-mcp-proxy.exe      (stdio↔TCP bridge spawned by AI clients)
 *
 * Scoop installs are portable-layout: both binaries land side by side in
 * ~/scoop/apps/android-ui-mcp-server/<version>/, which is exactly what the
 * app's `proxy_command_next_to_exe` resolution expects. Everything the app
 * needs at runtime (tray icon, docs, README) is embedded at compile time.
 *
 * This script must run on Windows (MSVC target); cross-compiling the Tauri
 * host from macOS/Linux is not supported. In Git Bash use npm.cmd to invoke
 * it: `npm.cmd run dist:windows`.
 */
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, copyFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const RELEASE_DIR = path.join(ROOT, 'release');
const APP_EXE = 'android-ui-mcp-server.exe';
const PROXY_EXE = 'android-mcp-proxy.exe';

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

function peSubsystem(file) {
  const image = readFileSync(file);
  if (image.length < 0x40) {
    throw new Error(`${file} is too small to be a PE image`);
  }
  const peOffset = image.readUInt32LE(0x3c);
  const optionalHeaderOffset = peOffset + 24;
  if (optionalHeaderOffset + 70 > image.length) {
    throw new Error(`${file} has a truncated PE optional header`);
  }
  if (image.readUInt32LE(peOffset) !== 0x00004550) {
    throw new Error(`${file} does not have a PE signature`);
  }
  const magic = image.readUInt16LE(optionalHeaderOffset);
  if (magic !== 0x10b && magic !== 0x20b) {
    throw new Error(`${file} has unknown PE optional-header magic 0x${magic.toString(16)}`);
  }
  return image.readUInt16LE(optionalHeaderOffset + 68);
}

function version() {
  return JSON.parse(readFileSync(path.join(ROOT, 'package.json'), 'utf8')).version;
}

function npmRun(script) {
  // Spawning npm.cmd directly throws EINVAL on Node >= 20.12.2 (batch files
  // require a shell since the CVE-2024-27980 hardening). When this script
  // itself runs under npm, npm_execpath points at the npm CLI entrypoint and
  // can be executed with the current node binary — no batch file involved.
  if (process.env.npm_execpath) {
    run(process.execPath, [process.env.npm_execpath, 'run', script]);
  } else {
    run('cmd.exe', ['/d', '/s', '/c', `npm run ${script}`]);
  }
}

function main() {
  if (process.platform !== 'win32') {
    throw new Error('[dist:windows] The Windows release build must run on Windows.');
  }

  // Tool docs and frontendDist are embedded at compile time, so both must be
  // regenerated before cargo compiles the app crate.
  npmRun('tool-docs');
  npmRun('build:ui');

  run('cargo', ['build', '--release', '-p', 'android-ui-mcp-server-app']);
  run('cargo', ['build', '--release', '-p', 'android-mcp-proxy']);

  const staged = path.join(RELEASE_DIR, '.windows-staging');
  rmSync(staged, { recursive: true, force: true });
  mkdirSync(staged, { recursive: true });
  for (const exe of [APP_EXE, PROXY_EXE]) {
    const built = path.join(ROOT, 'target', 'release', exe);
    assertFile(built, `${exe} missing`);
    // Windows allocates a visible console for console-subsystem processes.
    // The proxy must remain GUI-subsystem even though it uses inherited
    // stdio pipes; Scoop also derives the shim subsystem from this target.
    if (exe === PROXY_EXE && peSubsystem(built) !== 2) {
      throw new Error(
        `${exe} must use the Windows GUI subsystem (2); console windows would flash for MCP clients`,
      );
    }
    copyFileSync(built, path.join(staged, exe));
  }

  mkdirSync(RELEASE_DIR, { recursive: true });
  const asset = path.join(RELEASE_DIR, `Android-UI-MCP-Server-${version()}-windows-x64.zip`);
  rmSync(asset, { force: true });
  // PowerShell's Compress-Archive is the zero-dependency zip writer on
  // Windows runners; paths are simple filenames so no escaping pitfalls.
  run('powershell', [
    '-NoProfile',
    '-Command',
    `Compress-Archive -Path '${APP_EXE}','${PROXY_EXE}' -DestinationPath '${asset}' -CompressionLevel Optimal`,
  ], staged);
  rmSync(staged, { recursive: true, force: true });

  const sizeMb = statSync(asset).size / 1024 / 1024;
  console.log(`[dist:windows] created ${asset} (${sizeMb.toFixed(1)} MB)`);
}

try {
  main();
} catch (error) {
  console.error(error instanceof Error ? error.message : error);
  process.exit(1);
}
