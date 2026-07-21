#!/usr/bin/env node
/**
 * WinGet manifest publisher for android-mcp-server.
 *
 * Reads the current version from package.json, locates the installer
 * (locally in release/ or by downloading it from the GitHub release), computes
 * its SHA-256 hash, and updates the three WinGet manifest files under
 * public/winget/ with the correct version and hash. Finally, it prints
 * instructions for submitting the manifests to microsoft/winget-pkgs.
 *
 * Usage:
 *   npm run publish:winget                 # compute hash + update manifests
 *   npm run publish:winget -- --dry-run    # preview only, no file changes
 *   node scripts/publishWinget.mjs
 *   node scripts/publishWinget.mjs --dry-run
 *
 * Prerequisites:
 *   - The Windows installer has been built (`npm run dist:tauri:offline`) and either:
 *       * is present locally in release/, or
 *       * has been uploaded to a GitHub release tagged v<version>.
 *   - version bumped in package.json to match the release you are publishing.
 *
 * Exit codes:
 *   0 - manifests updated (or dry-run completed) successfully
 *   1 - preflight or update failure
 */

import { createHash } from 'node:crypto';
import {
  createWriteStream,
  existsSync,
  readdirSync,
  readFileSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { pipeline } from 'node:stream/promises';
import { fileURLToPath } from 'node:url';
import { GITHUB_OWNER, GITHUB_REPO, WINGET_PACKAGE_ID } from './projectInfo.mjs';

const __dirname = dirname(fileURLToPath(import.meta.url));
const projectRoot = resolve(__dirname, '..');
const pkgPath = resolve(projectRoot, 'package.json');
const wingetDir = resolve(projectRoot, 'public', 'winget');

const TAG = '[winget-publish]';
const isDryRun = process.argv.slice(2).includes('--dry-run');

const EXE_FILE_RE = /\.exe$/i;
const INSTALLER_SHA256_AUTO_RE = /InstallerSha256:\s*AUTO\b/;
const INSTALLER_SHA256_HASH_RE = /InstallerSha256:\s*[0-9a-fA-F]{64}\b/;
const INSTALLER_URL_RE = /InstallerUrl:\s*.*/;
const PACKAGE_VERSION_RE = /PackageVersion:\s*(\S+)/;

// Manifest file names (relative to public/winget/).
const MANIFEST_PACKAGE = `${WINGET_PACKAGE_ID}.yaml`;
const MANIFEST_INSTALLER = `${WINGET_PACKAGE_ID}.installer.yaml`;
const MANIFEST_LOCALE = `${WINGET_PACKAGE_ID}.locale.en-US.yaml`;

// GitHub release constants (from centralized projectInfo.mjs).
const REPO_OWNER = GITHUB_OWNER;
const REPO_NAME = GITHUB_REPO;
const PACKAGE_ID = WINGET_PACKAGE_ID;

/**
 * Logs a status message with the [winget-publish] prefix.
 * @param  {...any} args - Values to print.
 */
function log(...args) {
  console.log(TAG, ...args);
}

/**
 * Reads and parses package.json.
 * @returns {{name: string, version: string}}
 */
function readPackage() {
  const raw = readFileSync(pkgPath, 'utf8');
  return JSON.parse(raw);
}

/**
 * Computes the SHA-256 hash of a file by streaming it through crypto.
 * @param {string} filePath - Absolute path to the file to hash.
 * @returns {Promise<string>} The lowercase hex SHA-256 digest.
 */
async function computeSha256(filePath) {
  const hash = createHash('sha256');
  const { createReadStream } = await import('node:fs');
  const stream = createReadStream(filePath);
  for await (const chunk of stream) {
    hash.update(chunk);
  }
  return hash.digest('hex');
}

/**
 * Builds the GitHub release download URL for the NSIS installer.
 * @param {string} version - The package version (e.g. "2.0.0").
 * @returns {string} The installer download URL.
 */
function buildInstallerUrl(version) {
  const fileName = `Android-UI-MCP-Server-Setup-${version}.exe`;
  return `https://github.com/${REPO_OWNER}/${REPO_NAME}/releases/download/v${version}/${fileName}`;
}

/**
 * Attempts to find the installer locally — checks release/ and the Tauri
 * build output directory.
 * @param {string} version - The package version.
 * @returns {string|null} Absolute path to the local installer, or null if not found.
 */
function findLocalInstaller(version) {
  const releaseDir = resolve(projectRoot, 'release');
  if (existsSync(releaseDir)) {
    const candidates = [
      `Android UI MCP Server Setup ${version}.exe`, // legacy electron-builder (spaces)
      `Android-UI-MCP-Server-Setup-${version}.exe`, // release-asset style (dashes)
    ];

    for (const name of candidates) {
      const full = join(releaseDir, name);
      if (existsSync(full) && statSync(full).isFile()) {
        return full;
      }
    }

    // Fallback: scan release/ for any .exe matching the version.
    try {
      for (const entry of readdirSync(releaseDir)) {
        if (EXE_FILE_RE.test(entry) && entry.includes(version)) {
          return join(releaseDir, entry);
        }
      }
    } catch {
      // ignore
    }
  }

  // Check Tauri build output directly (before finalizeTauri.mjs runs)
  const tauriExe = resolve(
    projectRoot,
    'installer',
    'src-tauri',
    'target',
    'release',
    'android-ui-mcp-installer.exe',
  );
  if (existsSync(tauriExe) && statSync(tauriExe).isFile()) {
    return tauriExe;
  }

  return null;
}

/**
 * Downloads a file from a URL to a local path, streaming to disk.
 * @param {string} url - The URL to download.
 * @param {string} dest - Absolute destination path.
 * @returns {Promise<void>}
 */
async function downloadFile(url, dest) {
  const res = await fetch(url, { redirect: 'follow' });
  if (!res.ok || !res.body) {
    throw new Error(`Download failed: HTTP ${res.status} ${res.statusText} for ${url}`);
  }
  const writer = createWriteStream(dest);
  await pipeline(res.body, writer);
}

/**
 * Replaces all occurrences of a version string and the AUTO hash placeholder in
 * a manifest file's text. Only rewrites the file when content actually changes.
 * @param {string} fileAbsPath - Absolute path to the manifest file.
 * @param {string} oldVersion - The version currently in the manifest.
 * @param {string} newVersion - The version to write.
 * @param {string} sha256 - The SHA-256 hash to substitute for "AUTO".
 * @returns {boolean} True if the file was (or would be) changed.
 */
function updateManifest(fileAbsPath, oldVersion, newVersion, sha256) {
  let content = readFileSync(fileAbsPath, 'utf8');
  const original = content;

  if (oldVersion && oldVersion !== newVersion) {
    content = content.split(`PackageVersion: ${oldVersion}`).join(`PackageVersion: ${newVersion}`);
  }
  // Replace the AUTO placeholder (and any stale hash) in the installer manifest.
  content = content.replace(INSTALLER_SHA256_AUTO_RE, `InstallerSha256: ${sha256}`);
  // Also refresh a previously-written hash so re-runs stay idempotent.
  content = content.replace(INSTALLER_SHA256_HASH_RE, `InstallerSha256: ${sha256}`);
  // Keep the InstallerUrl in sync with the current version.
  content = content.replace(INSTALLER_URL_RE, `InstallerUrl: ${buildInstallerUrl(newVersion)}`);

  const changed = content !== original;
  if (changed && !isDryRun) {
    writeFileSync(fileAbsPath, content, 'utf8');
  }
  return changed;
}

/**
 * Prints the submission instructions for winget-pkgs.
 * @param {string} version - The package version being published.
 */
function printSubmissionInstructions(version) {
  const manifestPath = `manifests/m/marcinuliasz/AndroidMCPServer/${version}`;
  log('');
  log('=== Submit to winget-pkgs ===');
  log('1. Fork https://github.com/microsoft/winget-pkgs');
  log(`2. Copy the manifest files into:  ${manifestPath}/`);
  log(`     - ${MANIFEST_PACKAGE}`);
  log(`     - ${MANIFEST_INSTALLER}`);
  log(`     - ${MANIFEST_LOCALE}`);
  log('3. Create a pull request titled:');
  log(`     Add ${PACKAGE_ID} version ${version}`);
  log('');
  log('Once the PR is merged, the package becomes installable via:');
  log(`     winget install ${PACKAGE_ID}`);
  log('');
}

async function main() {
  const pkg = readPackage();
  const version = pkg.version;
  log(`Package: ${pkg.name}`);
  log(`Version: ${version}`);

  if (isDryRun) {
    log('Dry-run mode enabled — no files will be modified.');
  }

  // 1. Locate the installer manifest.
  const installerManifestPath = resolve(wingetDir, MANIFEST_INSTALLER);
  if (!existsSync(installerManifestPath)) {
    log(`Installer manifest not found: ${installerManifestPath}`);
    log('Run this script from the project root.');
    process.exit(1);
  }

  // 2. Determine the current version recorded in the installer manifest.
  const installerText = readFileSync(installerManifestPath, 'utf8');
  const versionMatch = installerText.match(PACKAGE_VERSION_RE);
  const manifestVersion = versionMatch ? versionMatch[1] : version;
  log(`Manifest version: ${manifestVersion}`);

  // 3. Locate the NSIS installer — prefer local, fall back to download.
  let installerPath = findLocalInstaller(version);
  let downloaded = false;
  if (installerPath) {
    log(`Found local installer: ${installerPath}`);
  } else {
    const url = buildInstallerUrl(version);
    log(`No local installer found. Downloading from GitHub release:`);
    log(`  ${url}`);
    const tmpFile = join(tmpdir(), `android-mcp-server-${version}.exe`);
    try {
      await downloadFile(url, tmpFile);
      installerPath = tmpFile;
      downloaded = true;
      log(`Downloaded to: ${installerPath}`);
    } catch (err) {
      log('Failed to download the installer.');
      log('Build it first with `npm run dist:win` and upload it to the GitHub');
      log(`release tagged v${version}, or keep it in release/.`);
      console.error(err.message);
      process.exit(1);
    }
  }

  // 4. Compute the SHA-256 hash.
  log('Computing SHA-256 hash...');
  const sha256 = await computeSha256(installerPath);
  log(`SHA-256: ${sha256}`);

  // 5. Update all three manifest files.
  const packageManifestPath = resolve(wingetDir, MANIFEST_PACKAGE);
  const localeManifestPath = resolve(wingetDir, MANIFEST_LOCALE);
  const targets = [
    { label: MANIFEST_PACKAGE, path: packageManifestPath, hasHash: false },
    { label: MANIFEST_INSTALLER, path: installerManifestPath, hasHash: true },
    { label: MANIFEST_LOCALE, path: localeManifestPath, hasHash: false },
  ];

  for (const target of targets) {
    if (!existsSync(target.path)) {
      log(`Warning: manifest not found, skipping: ${target.label}`);
      continue;
    }
    const changed = updateManifest(target.path, manifestVersion, version, sha256);
    if (changed) {
      if (isDryRun) {
        log(`Would update: ${target.label}`);
      } else {
        log(`Updated:      ${target.label}`);
      }
    } else {
      log(`Up to date:   ${target.label}`);
    }
  }

  if (downloaded && installerPath) {
    // Best-effort cleanup of the temp download.
    try {
      const { unlinkSync } = await import('node:fs');
      unlinkSync(installerPath);
    } catch {
      // ignore
    }
  }

  if (isDryRun) {
    log('Dry run complete. No files were modified.');
  } else {
    log('Manifests updated successfully.');
  }

  // 6. Print submission instructions.
  printSubmissionInstructions(version);
}

main().catch((err) => {
  log('Unexpected error.');
  console.error(err);
  process.exit(1);
});
