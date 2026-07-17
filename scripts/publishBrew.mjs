#!/usr/bin/env node

/**
 * Publishes the Android UI MCP Server Homebrew formula.
 *
 * Reads package.json for the current version, locates the macOS installer
 * (.dmg) either locally in release/ or by downloading it from the matching
 * GitHub release, computes its SHA256, and updates the Homebrew formula
 * at public/brew/android-mcp-server.rb with the correct version, URL and hash.
 *
 * Usage:
 *   node scripts/publishBrew.mjs          # update the formula in place
 *   node scripts/publishBrew.mjs --dry-run # show what would be done
 *
 * Prerequisite: a GitHub release tagged v<version> must exist and contain the
 * macOS .dmg installer as an asset (produced by `cargo tauri build` on macOS).
 */

import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  createWriteStream,
  existsSync,
  mkdirSync,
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
const FORMULA_PATH = path.join(PROJECT_ROOT, 'public', 'brew', 'android-mcp-server.rb');
const RELEASE_DIR = path.join(PROJECT_ROOT, 'release');
const GITHUB_OWNER = 'marcin-uliasz';
const GITHUB_REPO = 'android-ui-mcp-server';

const DRY_RUN = process.argv.includes('--dry-run');

/**
 * Print a status message with the [brew-publish] prefix.
 * @param {string} message
 */
function log(message) {
  console.log(`[brew-publish] ${message}`);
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
 * Find the macOS installer locally — checks release/ for .dmg files.
 * @param {string} version
 * @returns {string|null}
 */
function findLocalInstaller(version) {
  if (!existsSync(RELEASE_DIR)) return null;

  const candidates = readdirSync(RELEASE_DIR).filter((name) => name.endsWith('.dmg'));

  // Prefer a file whose name contains the current version.
  const match = candidates.find((name) => name.includes(version));
  if (match) return path.join(RELEASE_DIR, match);
  if (candidates.length > 0) return path.join(RELEASE_DIR, candidates[0]);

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
  const dir = path.dirname(destPath);
  if (!existsSync(dir)) mkdirSync(dir, { recursive: true });
  const fileStream = createWriteStream(destPath);
  await pipeline(Readable.fromWeb(response.body), fileStream);
}

/**
 * Build the GitHub release download URL for the macOS .dmg installer.
 * Supports both Intel (x64) and Apple Silicon (aarch64) builds.
 * @param {string} version
 * @param {string} arch - 'x64' or 'aarch64'
 * @returns {string}
 */
function buildReleaseUrl(version, arch) {
  const archSuffix = arch === 'aarch64' ? '-aarch64' : '';
  return `https://github.com/${GITHUB_OWNER}/${GITHUB_REPO}/releases/download/v${version}/Android-UI-MCP-Server_${version}${archSuffix}_darwin.dmg`;
}

/**
 * Generate the Homebrew formula Ruby code.
 * @param {string} version
 * @param {string} url
 * @param {string} hash
 * @returns {string}
 */
function generateFormula(version, url, hash) {
  return `class AndroidMcpServer < Formula
  desc "Android MCP Server with UIAutomator2 UI Automation, WebView support, OCR and Image Recognition"
  homepage "https://github.com/${GITHUB_OWNER}/${GITHUB_REPO}"
  version "${version}"
  url "${url}"
  sha256 "${hash}"
  license "MIT"

  # The app is a self-contained Tauri binary — no runtime dependencies needed.
  depends_on

  def install
    # The .dmg contains the .app bundle. We install it to /Applications
    # via Homebrew's Caskroom symlink, or extract the binary directly.
    # For a CLI-only install, the binary can be placed in bin/.
    libexec.install Dir["*"]
    (bin/"android-ui-mcp-server").write_env_script(
      libexec/"Android UI MCP Server.app/Contents/MacOS/Android UI MCP Server",
      {}
    )
  end

  test do
    assert_match "Android UI MCP Server", shell_output("#{bin}/android-ui-mcp-server --version 2>&1", 0)
  end
end
`;
}

/**
 * Print instructions for submitting the formula to a Homebrew tap.
 * @param {string} version
 */
function printSubmissionInstructions(version) {
  log('To publish the updated formula to a Homebrew tap:');
  console.log('');
  console.log('  1. Clone your Homebrew tap repository (e.g. marcin-uliasz/homebrew-tap):');
  console.log('     git clone https://github.com/marcin-uliasz/homebrew-tap.git');
  console.log('     cd homebrew-tap');
  console.log('');
  console.log('  2. Copy the formula into the tap:');
  console.log(
    '     cp ../android-ui-mcp-server/public/brew/android-mcp-server.rb ./Formula/android-mcp-server.rb',
  );
  console.log('');
  console.log(`  3. Commit and push (version ${version}):`);
  console.log('     git add Formula/android-mcp-server.rb');
  console.log(`     git commit -m "android-mcp-server: update to ${version}"`);
  console.log('     git push origin main');
  console.log('');
  console.log('  4. Users install / update via:');
  console.log('     brew tap marcin-uliasz/tap https://github.com/marcin-uliasz/homebrew-tap');
  console.log('     brew install android-mcp-server');
  console.log('     # or, if already installed: brew upgrade android-mcp-server');
  console.log('');
}

async function main() {
  log(DRY_RUN ? 'Dry-run mode — no files will be modified.' : 'Starting Homebrew formula publish.');

  // 1. Read package.json for the current version.
  const packageJsonPath = path.join(PROJECT_ROOT, 'package.json');
  const packageJson = JSON.parse(readFileSync(packageJsonPath, 'utf8'));
  const version = packageJson.version;
  log(`Current version from package.json: ${version}`);

  // 2. Determine the target architecture — default to aarch64 (Apple Silicon).
  const arch = process.argv.includes('--x64') ? 'x64' : 'aarch64';
  log(`Target architecture: ${arch}`);

  // 3. Locate the macOS .dmg installer — prefer local release/, otherwise download.
  const releaseUrl = buildReleaseUrl(version, arch);
  let installerPath = findLocalInstaller(version);
  let downloaded = false;

  if (installerPath) {
    log(`Found local installer: ${installerPath}`);
  } else {
    log('No local .dmg found in release/ — will download from GitHub release.');
    installerPath = path.join(RELEASE_DIR, `Android-UI-MCP-Server_${version}_darwin.dmg`);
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
  if (DRY_RUN && !existsSync(installerPath)) {
    hash = 'AUTO';
    log('[dry-run] No installer available to hash — leaving placeholder.');
  } else {
    const size = statSync(installerPath).size;
    hash = computeSha256(installerPath);
    log(`Installer size: ${(size / (1024 * 1024)).toFixed(2)} MB`);
    log(`SHA256: ${hash}`);
  }

  // 5. Generate the formula.
  const formula = generateFormula(version, releaseUrl, hash);

  // 6. Write the formula (or just show a summary in dry-run).
  if (DRY_RUN) {
    log('[dry-run] Formula would be updated with:');
    console.log(`  version: ${version}`);
    console.log(`  url: ${releaseUrl}`);
    console.log(`  hash: ${hash}`);
  } else {
    const formulaDir = path.dirname(FORMULA_PATH);
    if (!existsSync(formulaDir)) mkdirSync(formulaDir, { recursive: true });
    writeFileSync(FORMULA_PATH, formula, 'utf8');
    log(`Formula written to ${FORMULA_PATH}`);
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
