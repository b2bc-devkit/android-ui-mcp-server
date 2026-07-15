/**
 * Wrapper script that sets up the build environment for `tauri build` on Windows.
 *
 * Problem: `tauri build` requires both:
 *   1. `cargo` (Rust toolchain) in PATH — typically at ~/.cargo/bin
 *   2. The MSVC linker (`link.exe`) and related tools — provided by Visual Studio
 *      Build Tools, but only accessible after running vcvars64.bat which sets
 *      up INCLUDE, LIB, PATH, and other environment variables.
 *
 * If scoop is installed, its BusyBox `link.exe` at ~/scoop/shims/link.exe
 * shadows the MSVC linker unless vcvars64.bat is run first. cross-env alone
 * cannot solve this because vcvars64.bat sets many variables beyond just PATH.
 *
 * This script:
 *   - Locates vcvars64.bat (VS 2026 Build Tools preferred, falls back to VS 2022)
 *   - Locates cargo.exe (~/.cargo/bin or %USERPROFILE%\.cargo\bin)
 *   - Spawns a cmd.exe process that runs vcvars64.bat, then tauri build
 *     with the requested features, all in one shell session
 *   - Passes through stdout/stderr in real time so the user sees build progress
 *
 * Usage:
 *   node scripts/buildTauri.mjs                 # offline (default)
 *   node scripts/buildTauri.mjs online          # online variant
 *   node scripts/buildTauri.mjs offline --debug # debug build
 *
 * Environment variables:
 *   CARGO_TARGET_DIR — if set, overrides the default target directory
 *     (useful for avoiding Windows Defender file-lock issues on the default
 *     installer/src-tauri/target/ path)
 */

import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const ROOT = path.resolve(import.meta.dirname, '..');
const INSTALLER_DIR = path.join(ROOT, 'installer');

// Parse CLI args: first positional arg is the variant (offline/online),
// remaining args are passed through to `tauri build`.
const args = process.argv.slice(2);
const variant = args[0] === 'online' ? 'online' : 'offline';
const extraArgs = args.filter((a) => a !== 'online' && a !== 'offline');

// --- Locate cargo.exe -------------------------------------------------------
const cargoBin = path.join(os.homedir(), '.cargo', 'bin');
const cargoExe = process.env.CARGO_HOME
  ? path.join(process.env.CARGO_HOME, 'bin', 'cargo.exe')
  : path.join(cargoBin, 'cargo.exe');

if (!existsSync(cargoExe)) {
  console.error(`cargo.exe not found at: ${cargoExe}`);
  console.error('Install the Rust toolchain via https://rustup.rs/');
  process.exit(1);
}

// --- Locate vcvars64.bat ----------------------------------------------------
// Search common VS installation paths for vcvars64.bat.
// VS 2026 (MSVC v145) is preferred; VS 2022 (MSVC v143) is the fallback.
const vsPaths = [
  // VS 2026 Build Tools (choco: visualstudio2026buildtools)
  'C:\\Program Files (x86)\\Microsoft Visual Studio\\18\\BuildTools\\VC\\Auxiliary\\Build\\vcvars64.bat',
  // VS 2026 Community / Professional / Enterprise
  'C:\\Program Files\\Microsoft Visual Studio\\18\\Community\\VC\\Auxiliary\\Build\\vcvars64.bat',
  'C:\\Program Files\\Microsoft Visual Studio\\18\\Professional\\VC\\Auxiliary\\Build\\vcvars64.bat',
  'C:\\Program Files\\Microsoft Visual Studio\\18\\Enterprise\\VC\\Auxiliary\\Build\\vcvars64.bat',
  // VS 2022 Build Tools (winget: Microsoft.VisualStudio.2022.BuildTools)
  'C:\\Program Files (x86)\\Microsoft Visual Studio\\2022\\BuildTools\\VC\\Auxiliary\\Build\\vcvars64.bat',
  // VS 2022 Community / Professional / Enterprise
  'C:\\Program Files\\Microsoft Visual Studio\\2022\\Community\\VC\\Auxiliary\\Build\\vcvars64.bat',
  'C:\\Program Files\\Microsoft Visual Studio\\2022\\Professional\\VC\\Auxiliary\\Build\\vcvars64.bat',
  'C:\\Program Files\\Microsoft Visual Studio\\2022\\Enterprise\\VC\\Auxiliary\\Build\\vcvars64.bat',
];

const vcvars = vsPaths.find((p) => existsSync(p));

if (!vcvars) {
  console.error('vcvars64.bat not found in any Visual Studio installation.');
  console.error('Install VS 2026 Build Tools with the "C++ build tools" workload:');
  console.error('  choco install visualstudio2026buildtools --package-parameters');
  console.error(
    '    "--add Microsoft.VisualStudio.Workload.VCTools --includeRecommended --quiet" -y',
  );
  console.error('Or VS 2022 Build Tools:');
  console.error('  winget install Microsoft.VisualStudio.2022.BuildTools');
  process.exit(1);
}

// --- Build the cmd.exe command line -----------------------------------------
// We construct a single cmd.exe /c command that:
//   1. Calls vcvars64.bat (sets up MSVC environment)
//   2. Prepends ~/.cargo/bin to PATH (so cargo/rustc are available)
//   3. Changes to the installer/ directory
//   4. Runs `npx tauri build --features <variant> [extraArgs]`
//
// All of this runs in a single cmd.exe process so the environment variables
// set by vcvars64.bat are visible to the tauri build command.
//
// We write the commands to a temporary .bat file instead of passing them
// directly to `cmd.exe /c "..."` because Node's spawn on Windows mangles
// embedded quotes in arguments with spaces — the vcvars64.bat path contains
// spaces ("Program Files (x86)"), and the quote escaping breaks.
const cargoDir = path.dirname(cargoExe);
const tauriArgs = ['build', '--features', variant, ...extraArgs];
const tauriCmd = `npx tauri ${tauriArgs.join(' ')}`;

const batContent = [
  '@echo off',
  `call "${vcvars}"`,
  `set "PATH=%PATH%;${cargoDir}"`,
  `cd /d "${INSTALLER_DIR}"`,
  tauriCmd,
  '',
].join('\r\n');

// Write the temp .bat to a temp directory (avoids polluting the project)
const tempDir = mkdtempSync(path.join(os.tmpdir(), 'tauri-build-'));
const batPath = path.join(tempDir, 'build-tauri.bat');
writeFileSync(batPath, batContent, 'utf8');

console.log(`=== Building Tauri installer (${variant}) ===`);
console.log(`  MSVC:  ${vcvars}`);
console.log(`  Cargo: ${cargoExe}`);
console.log(`  Dir:   ${INSTALLER_DIR}`);
console.log(`  Cmd:   ${tauriCmd}`);
if (process.env.CARGO_TARGET_DIR) {
  console.log(`  CARGO_TARGET_DIR: ${process.env.CARGO_TARGET_DIR}`);
}
console.log('');

// --- Spawn cmd.exe and stream output ----------------------------------------
const child = spawn('cmd.exe', ['/c', batPath], {
  stdio: 'inherit',
  env: process.env,
  windowsHide: false,
});

// Clean up the temp .bat file on close or signal.
const cleanupTempDir = () => {
  rmSync(tempDir, { recursive: true, force: true });
};
process.on('SIGINT', cleanupTempDir);
process.on('SIGTERM', cleanupTempDir);

child.on('close', (code) => {
  cleanupTempDir();

  if (code !== 0) {
    console.error(`\nTauri build failed with exit code ${code}`);
    process.exit(code ?? 1);
  }
  console.log('\nTauri build completed successfully.');
});
