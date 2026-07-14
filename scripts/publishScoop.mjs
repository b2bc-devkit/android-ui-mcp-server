#!/usr/bin/env node

/**
 * Publishes the Android UI MCP Server Scoop manifest.
 *
 * Reads package.json for the current version, locates the installer
 * (either locally in release/ or by downloading it from the matching GitHub
 * release), computes its SHA256, and updates the Scoop manifest at
 * public/scoop/android-mcp-server.json with the correct version, URL and hash.
 *
 * Usage:
 *   node scripts/publishScoop.mjs          # update the manifest in place
 *   node scripts/publishScoop.mjs --dry-run # show what would be done
 *
 * Prerequisite: a GitHub release tagged v<version> must exist and contain the
 * installer as an asset (produced by `npm run dist:tauri:offline`).
 */

import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  createWriteStream,
  existsSync,
  readdirSync,
  readFileSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, '..');
const MANIFEST_PATH = path.join(PROJECT_ROOT, 'public', 'scoop', 'android-mcp-server.json');
const RELEASE_DIR = path.join(PROJECT_ROOT, 'release');
const GITHUB_OWNER = 'marcin-uliasz';
const GITHUB_REPO = 'android-ui-mcp-server';

const DRY_RUN = process.argv.includes('--dry-run');

/**
 * Print a status message with the [scoop-publish] prefix.
 * @param {string} message
 */
function log(message) {
  console.log(`[scoop-publish] ${message}`);
}

/**
 * Run a shell command and return its trimmed stdout. Throws on non-zero exit.
 * @param {string[]} command
 * @returns {Promise<string>}
 */
function _runCommand(command) {
  return new Promise((resolve, reject) => {
    const child = spawn(command[0], command.slice(1), { cwd: PROJECT_ROOT });
    let stdout = '';
    let stderr = '';
    child.stdout.on('data', (chunk) => {
      stdout += chunk;
    });
    child.stderr.on('data', (chunk) => {
      stderr += chunk;
    });
    child.on('error', reject);
    child.on('close', (code) => {
      if (code !== 0) {
        reject(new Error(`Command ${command.join(' ')} exited with code ${code}\n${stderr}`));
      } else {
        resolve(stdout.trim());
      }
    });
  });
}

/**
 * Compute the SHA256 hash of a file.
 * @param {string} filePath
 * @returns {string} lowercase hex digest
 */
function computeSha256(filePath) {
  const hash = createHash('sha256');
  const buffer = readFileSync(filePath);
  hash.update(buffer);
  return hash.digest('hex');
}

/**
 * Find the installer locally — checks release/ and the Tauri build output.
 * @param {string} version
 * @returns {string|null}
 */
function findLocalInstaller(version) {
  // 1. Check release/ for the finalized installer
  if (existsSync(RELEASE_DIR)) {
    const candidates = readdirSync(RELEASE_DIR).filter(
      (name) => name.endsWith('.exe') && name.toLowerCase().includes('setup'),
    );
    // Prefer a file whose name contains the current version.
    const match = candidates.find((name) => name.includes(version));
    if (match) return path.join(RELEASE_DIR, match);
    if (candidates.length > 0) return path.join(RELEASE_DIR, candidates[0]);
  }

  // 2. Check Tauri build output directly (before finalizeTauri.mjs runs)
  const tauriExe = path.join(
    PROJECT_ROOT,
    'installer',
    'src-tauri',
    'target',
    'release',
    'android-ui-mcp-installer.exe',
  );
  if (existsSync(tauriExe)) return tauriExe;

  return null;
}

/**
 * Download a file from a URL to a local path using a streaming fetch.
 * @param {string} url
 * @param {string} destPath
 */
async function downloadFile(url, destPath) {
  log(`Downloading ${url}`);
  const response = await fetch(url, { redirect: 'follow' });
  if (!response.ok || !response.body) {
    throw new Error(`Download failed: HTTP ${response.status} ${response.statusText}`);
  }
  const fileStream = createWriteStream(destPath);
  await pipeline(Readable.fromWeb(response.body), fileStream);
}

/**
 * Build the GitHub release download URL for the installer asset.
 * @param {string} version
 * @returns {string}
 */
function buildReleaseUrl(version) {
  return `https://github.com/${GITHUB_OWNER}/${GITHUB_REPO}/releases/download/v${version}/Android-UI-MCP-Server-Setup-${version}.exe`;
}

/**
 * Print instructions for submitting the manifest to a Scoop bucket.
 * @param {string} version
 */
function printSubmissionInstructions(version) {
  log('To publish the updated manifest to a Scoop bucket:');
  console.log('');
  console.log('  1. Clone your Scoop bucket repository (e.g. marcin-uliasz/scoop-bucket):');
  console.log('     git clone https://github.com/marcin-uliasz/scoop-bucket.git');
  console.log('     cd scoop-bucket');
  console.log('');
  console.log('  2. Copy the manifest into the bucket:');
  console.log(
    '     cp ../android-ui-mcp-server/public/scoop/android-mcp-server.json ./bucket/android-mcp-server.json',
  );
  console.log('');
  console.log(`  3. Commit and push (version ${version}):`);
  console.log('     git add bucket/android-mcp-server.json');
  console.log(`     git commit -m "android-mcp-server: update to ${version}"`);
  console.log('     git push origin main');
  console.log('');
  console.log('  4. Users install / update via:');
  console.log('     scoop bucket add marcin-uliasz https://github.com/marcin-uliasz/scoop-bucket');
  console.log('     scoop install android-mcp-server');
  console.log('     # or, if already installed: scoop update android-mcp-server');
  console.log('');
}

async function main() {
  log(DRY_RUN ? 'Dry-run mode — no files will be modified.' : 'Starting Scoop manifest publish.');

  // 1. Read package.json for the current version.
  const packageJsonPath = path.join(PROJECT_ROOT, 'package.json');
  const packageJson = JSON.parse(readFileSync(packageJsonPath, 'utf8'));
  const version = packageJson.version;
  log(`Current version from package.json: ${version}`);

  // 2. Read the existing manifest template.
  if (!existsSync(MANIFEST_PATH)) {
    throw new Error(`Manifest not found: ${MANIFEST_PATH}`);
  }
  const manifest = JSON.parse(readFileSync(MANIFEST_PATH, 'utf8'));

  // 3. Locate the NSIS installer — prefer local release/, otherwise download.
  const releaseUrl = buildReleaseUrl(version);
  let installerPath = findLocalInstaller(version);
  let downloaded = false;

  if (installerPath) {
    log(`Found local installer: ${installerPath}`);
  } else {
    log('No local installer found in release/ — will download from GitHub release.');
    installerPath = path.join(RELEASE_DIR, `Android-UI-MCP-Server-Setup-${version}.exe`);
    if (!DRY_RUN) {
      await downloadFile(releaseUrl, installerPath);
      downloaded = true;
      log(`Downloaded installer to ${installerPath}`);
    } else {
      log(`[dry-run] Would download ${releaseUrl} -> ${installerPath}`);
    }
  }

  // 4. Compute the SHA256 hash.
  let hash;
  if (DRY_RUN && !installerPath) {
    hash = 'AUTO';
    log('[dry-run] No installer available to hash — leaving placeholder.');
  } else {
    const size = statSync(installerPath).size;
    hash = computeSha256(installerPath);
    log(`Installer size: ${(size / (1024 * 1024)).toFixed(2)} MB`);
    log(`SHA256: ${hash}`);
  }

  // 5. Update the manifest fields.
  const updatedManifest = {
    ...manifest,
    version,
    url: releaseUrl,
    hash,
    autoupdate: {
      url: `https://github.com/${GITHUB_OWNER}/${GITHUB_REPO}/releases/download/v$version/Android-UI-MCP-Server-Setup-$version.exe`,
    },
  };

  // 6. Write the updated manifest (or just show the diff in dry-run).
  if (DRY_RUN) {
    log('[dry-run] Manifest would be updated with:');
    console.log(
      JSON.stringify(
        { version: updatedManifest.version, url: updatedManifest.url, hash: updatedManifest.hash },
        null,
        2,
      ),
    );
  } else {
    writeFileSync(MANIFEST_PATH, `${JSON.stringify(updatedManifest, null, 2)}\n`, 'utf8');
    log(`Manifest written to ${MANIFEST_PATH}`);
  }

  // 7. Clean up a downloaded installer.
  if (downloaded && existsSync(installerPath) && !DRY_RUN) {
    log(`(Downloaded installer left at ${installerPath} — delete it if unneeded.)`);
  }

  // 8. Print submission instructions.
  printSubmissionInstructions(version);

  log(DRY_RUN ? 'Dry-run complete — no changes made.' : 'Done.');
}

main().catch((error) => {
  log(`Error: ${error.message}`);
  process.exit(1);
});
