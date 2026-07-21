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
// Search common VS 2026 installation paths for vcvars64.bat.
// No fallback to older VS versions is allowed per project requirements.
const vsPaths = [
  // VS 2026 Build Tools (choco: visualstudio2026buildtools)
  'C:\\Program Files (x86)\\Microsoft Visual Studio\\18\\BuildTools\\VC\\Auxiliary\\Build\\vcvars64.bat',
  // VS 2026 Community / Professional / Enterprise
  'C:\\Program Files\\Microsoft Visual Studio\\18\\Community\\VC\\Auxiliary\\Build\\vcvars64.bat',
  'C:\\Program Files\\Microsoft Visual Studio\\18\\Professional\\VC\\Auxiliary\\Build\\vcvars64.bat',
  'C:\\Program Files\\Microsoft Visual Studio\\18\\Enterprise\\VC\\Auxiliary\\Build\\vcvars64.bat',
];

const vcvars = vsPaths.find((p) => existsSync(p));

if (!vcvars) {
  console.error('vcvars64.bat not found in any Visual Studio installation.');
  console.error('Install VS 2026 Build Tools with the "C++ build tools" workload:');
  console.error('  choco install visualstudio2026buildtools --package-parameters');
  console.error(
    '    "--add Microsoft.VisualStudio.Workload.VCTools --includeRecommended --quiet" -y',
  );
  process.exit(1);
}

// --- Build the cmd.exe command line -----------------------------------------
// We construct a single cmd.exe /c command that:
//   1. Calls vcvars64.bat (sets up MSVC environment)
//   2. Prepends ~/.cargo/bin to PATH (so cargo/rustc are available)
//   3. Changes to the installer/ directory
//   4. Runs `npx tauri build --features <variant> [extraArgs]`
//   5. (Optional) Signs the installer exe with signtool if
//      CODE_SIGNING_CERT_BASE64 + CODE_SIGNING_CERT_PASSWORD are set.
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

// --- Optional code signing --------------------------------------------------
// If CODE_SIGNING_CERT_BASE64 and CODE_SIGNING_CERT_PASSWORD are set (e.g.
// via GitHub Actions secrets), the installer exe is signed with signtool
// after the Tauri build completes. The certificate is decoded from base64
// to a .pfx file in the temp directory.
//
// On CI, also set CODE_SIGNING_CERT_SHA1 (thumbprint) to use Azure Key Vault
// signing via AzureSignTool (preferred over signtool for HSM-backed certs).
//
// Environment variables:
//   CODE_SIGNING_CERT_BASE64   — base64-encoded PFX certificate
//   CODE_SIGNING_CERT_PASSWORD — PFX password
//   CODE_SIGNING_TIMESTAMP_URL — RFC 3161 timestamp server (default:
//                                 http://timestamp.digicert.com)
//   CODE_SIGNING_CERT_SHA1     — (optional) cert thumbprint for Azure Key Vault
//   AZURE_KEY_VAULT_URL        — (optional) Azure Key Vault URL for AKV signing
//   AZURE_CLIENT_ID            — (optional) Azure service principal client ID
//   AZURE_CLIENT_SECRET        — (optional) Azure service principal secret
//   AZURE_TENANT_ID            — (optional) Azure tenant ID
const cargoTargetDir =
  process.env.CARGO_TARGET_DIR || path.join(INSTALLER_DIR, 'src-tauri', 'target');
const hasPfxCert =
  !!process.env.CODE_SIGNING_CERT_BASE64 && !!process.env.CODE_SIGNING_CERT_PASSWORD;
const hasAzureKeyVault = !!process.env.AZURE_KEY_VAULT_URL && !!process.env.CODE_SIGNING_CERT_SHA1;
const timestampUrl = process.env.CODE_SIGNING_TIMESTAMP_URL || 'http://timestamp.digicert.com';

// Write the temp .bat to a temp directory (avoids polluting the project)
// — created early so the PFX cert can be written there too.
const tempDir = mkdtempSync(path.join(os.tmpdir(), 'tauri-build-'));

// Build the signing commands (added to the .bat file after the Tauri build).
const signingCmds = [];
if (hasPfxCert || hasAzureKeyVault) {
  // Decode the PFX cert to a temp file (for PFX signing).
  let pfxPath = null;
  if (hasPfxCert) {
    pfxPath = path.join(tempDir, 'codesign.pfx');
    writeFileSync(pfxPath, Buffer.from(process.env.CODE_SIGNING_CERT_BASE64, 'base64'));
  }

  // Find signtool.exe (ships with Windows SDK, available after vcvars64.bat).
  // AzureSignTool is a .NET tool — if installed, prefer it for AKV signing.
  if (hasAzureKeyVault) {
    // Azure Key Vault signing via AzureSignTool (preferred for HSM-backed certs).
    signingCmds.push(
      `echo Signing installer with AzureSignTool (Azure Key Vault)...`,
      `azuresigntool sign --kvu "${process.env.AZURE_KEY_VAULT_URL}" ` +
        `--kvc "${process.env.CODE_SIGNING_CERT_SHA1}" ` +
        `--kvi "${process.env.AZURE_CLIENT_ID}" ` +
        `--kvs "${process.env.AZURE_CLIENT_SECRET}" ` +
        `--kvt "${process.env.AZURE_TENANT_ID}" ` +
        `--tr "${timestampUrl}" ` +
        `--td sha256 ` +
        `"${path.join(cargoTargetDir, 'release', 'bundle', 'nsis', 'Android UI MCP Server Setup_*.exe')}"`,
    );
  } else {
    // PFX signing via signtool.
    signingCmds.push(
      `echo Signing installer with signtool (PFX certificate)...`,
      `signtool sign /f "${pfxPath}" ` +
        `/p "${process.env.CODE_SIGNING_CERT_PASSWORD}" ` +
        `/tr "${timestampUrl}" ` +
        `/td sha256 ` +
        `/fd sha256 ` +
        `"${path.join(cargoTargetDir, 'release', 'bundle', 'nsis', 'Android UI MCP Server Setup_*.exe')}"`,
    );
  }
}

const batContent = [
  '@echo off',
  `call "${vcvars}"`,
  `set "PATH=%PATH%;${cargoDir}"`,
  `cd /d "${INSTALLER_DIR}"`,
  tauriCmd,
  ...signingCmds,
  '',
].join('\r\n');

// Write the temp .bat to the temp directory created above.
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
if (hasAzureKeyVault) {
  console.log(`  Code signing: Azure Key Vault (${process.env.AZURE_KEY_VAULT_URL})`);
} else if (hasPfxCert) {
  console.log(`  Code signing: PFX certificate (signtool)`);
} else {
  console.log(`  Code signing: disabled (no cert secrets)`);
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

child.on('error', (err) => {
  cleanupTempDir();
  console.error(`\nFailed to spawn cmd.exe: ${err.message}`);
  process.exit(1);
});

child.on('close', (code) => {
  cleanupTempDir();

  if (code !== 0) {
    console.error(`\nTauri build failed with exit code ${code}`);
    process.exit(code ?? 1);
  }
  console.log('\nTauri build completed successfully.');
});
