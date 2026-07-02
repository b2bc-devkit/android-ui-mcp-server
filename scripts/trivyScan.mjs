#!/usr/bin/env node
/**
 * Trivy CVE vulnerability scanner wrapper.
 *
 * Scans the project's npm dependencies (package-lock.json) and source tree
 * for known CVEs using Aqua Security's Trivy (https://aquasecurity.github.io/trivy/).
 *
 * Usage:
 *   npm run security:scan              # human-readable table output to stdout
 *   npm run security:scan:json         # write JSON report to trivy-report.json
 *   npm run security:scan:html         # write HTML report to trivy-report.html
 *
 * Exit codes:
 *   0 - scan completed, no vulnerabilities found (or only LOW/MEDIUM with --ignore-unfixed)
 *   1 - vulnerabilities found at HIGH/CRITICAL severity, or Trivy not installed
 *   2 - Trivy scan failed (crash, network issue, etc.)
 *
 * Trivy auto-download:
 *   If Trivy is not found on PATH, the script automatically downloads the latest
 *   release from https://github.com/aquasecurity/trivy/releases/latest/ into
 *   `<project>/build/trivy/` and uses that binary. No package manager required.
 */

import { execFileSync, spawnSync } from 'node:child_process';
import { createWriteStream, existsSync, mkdirSync, writeFileSync, readdirSync, statSync, unlinkSync } from 'node:fs';
import { resolve, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { request as httpsRequest } from 'node:https';
import { tmpdir } from 'node:os';

const __dirname = dirname(fileURLToPath(import.meta.url));
const projectRoot = resolve(__dirname, '..');
const buildDir = join(projectRoot, 'build');
const trivyDir = join(buildDir, 'trivy');

// Parse CLI args passed through from npm script
const userArgs = process.argv.slice(2);

// Defaults: scan the project filesystem for vulnerabilities, exit non-zero on HIGH/CRITICAL
const defaultArgs = [
  'fs',
  '--scanners', 'vuln',
  '--severity', 'HIGH,CRITICAL',
  '--ignore-unfixed',
  '--exit-code', '1',
  projectRoot
];

/**
 * Tries to execute `candidate --version` to check if a Trivy binary is available.
 * @param {string} candidate - Binary name or path.
 * @returns {string|null} The candidate if it works, null otherwise.
 */
function tryTrivy(candidate) {
  try {
    execFileSync(candidate, ['--version'], { stdio: 'pipe', encoding: 'utf8' });
    return candidate;
  } catch {
    return null;
  }
}

/**
 * Finds a Trivy binary: first on PATH, then in the project's build/trivy/ folder.
 * @returns {string|null} Path to the Trivy binary, or null if not found.
 */
function findTrivyLocal() {
  const pathCandidates = process.platform === 'win32'
    ? ['trivy', 'trivy.exe', 'C:\\Program Files\\trivy\\trivy.exe']
    : ['trivy'];

  for (const candidate of pathCandidates) {
    const found = tryTrivy(candidate);
    if (found) return found;
  }

  // Check build/trivy/ for a previously downloaded binary
  if (existsSync(trivyDir)) {
    const exeName = process.platform === 'win32' ? 'trivy.exe' : 'trivy';
    const localBin = join(trivyDir, exeName);
    if (existsSync(localBin)) {
      const found = tryTrivy(localBin);
      if (found) return found;
    }
    // On Unix, the binary might not have an extension — check all files
    if (process.platform !== 'win32') {
      try {
        for (const entry of readdirSync(trivyDir)) {
          const fullPath = join(trivyDir, entry);
          if (statSync(fullPath).isFile() && (entry === 'trivy' || entry.startsWith('trivy'))) {
            const found = tryTrivy(fullPath);
            if (found) return found;
          }
        }
      } catch {
        // ignore
      }
    }
  }

  return null;
}

/**
 * Fetches a URL and follows redirects (GitHub releases redirect to CDN).
 * @param {string} url - URL to fetch.
 * @param {function} onRedirect - Optional callback called with the redirect URL.
 * @returns {Promise<Buffer>} The response body as a Buffer.
 */
function fetchUrl(url, onRedirect) {
  return new Promise((resolvePromise, reject) => {
    httpsRequest(url, { method: 'GET', headers: { 'User-Agent': 'android-ui-mcp-server-trivyScan' } }, (res) => {
      // Follow redirects
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        if (onRedirect) onRedirect(res.headers.location);
        res.resume();
        fetchUrl(res.headers.location, onRedirect).then(resolvePromise).catch(reject);
        return;
      }
      if (res.statusCode !== 200) {
        res.resume();
        reject(new Error(`HTTP ${res.statusCode} for ${url}`));
        return;
      }
      const chunks = [];
      res.on('data', (chunk) => chunks.push(chunk));
      res.on('end', () => resolvePromise(Buffer.concat(chunks)));
      res.on('error', reject);
    }).on('error', reject).end();
  });
}

/**
 * Downloads a file to a destination path with progress logging.
 * @param {string} url - URL to download.
 * @param {string} destPath - Destination file path.
 * @returns {Promise<void>}
 */
function downloadFile(url, destPath) {
  return new Promise((resolvePromise, reject) => {
    const file = createWriteStream(destPath);
    let totalBytes = 0;
    let receivedBytes = 0;
    let lastProgressLog = 0;

    const doRequest = (requestUrl) => {
      httpsRequest(requestUrl, { method: 'GET', headers: { 'User-Agent': 'android-ui-mcp-server-trivyScan' } }, (res) => {
        if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
          res.resume();
          doRequest(res.headers.location);
          return;
        }
        if (res.statusCode !== 200) {
          res.resume();
          reject(new Error(`HTTP ${res.statusCode} for ${requestUrl}`));
          return;
        }
        totalBytes = parseInt(res.headers['content-length'] || '0', 10);
        res.on('data', (chunk) => {
          receivedBytes += chunk.length;
          const now = Date.now();
          if (now - lastProgressLog > 2000) {
            if (totalBytes > 0) {
              const pct = ((receivedBytes / totalBytes) * 100).toFixed(1);
              console.error(`[security:scan]   Downloading... ${pct}% (${(receivedBytes / 1048576).toFixed(1)} MB)`);
            } else {
              console.error(`[security:scan]   Downloading... ${(receivedBytes / 1048576).toFixed(1)} MB`);
            }
            lastProgressLog = now;
          }
        });
        res.pipe(file);
        file.on('finish', () => {
          file.close((err) => err ? reject(err) : resolvePromise());
        });
        file.on('error', (err) => {
          try { unlinkSync(destPath); } catch { /* ignore */ }
          reject(err);
        });
      }).on('error', reject).end();
    };

    doRequest(url);
  });
}

/**
 * Determines the appropriate Trivy release asset name for the current platform.
 * @returns {{asset: string, ext: string}} Asset filename and extension.
 */
function getPlatformAsset() {
  const platform = process.platform;
  const arch = process.arch;

  let osName;
  let archName;

  if (platform === 'linux') osName = 'Linux';
  else if (platform === 'darwin') osName = 'macOS';
  else if (platform === 'win32') osName = 'Windows';
  else throw new Error(`Unsupported platform: ${platform}`);

  if (arch === 'x64') archName = '64bit';
  else if (arch === 'arm64') {
    // macOS ARM uses ARM64, Linux ARM64 also uses ARM64
    archName = 'ARM64';
  } else if (arch === 'arm') archName = 'ARM';
  else throw new Error(`Unsupported arch: ${arch}`);

  const ext = platform === 'win32' ? 'zip' : 'tar.gz';
  // Asset name uses version placeholder — will be filled after fetching latest tag
  return { assetTemplate: `trivy_{version}_${osName}-${archName}.${ext}`, ext };
}

/**
 * Fetches the latest Trivy release tag from the GitHub API.
 * @returns {Promise<string>} Tag name without leading 'v' (e.g. "0.72.0").
 */
async function getLatestTrivyVersion() {
  const body = await fetchUrl('https://api.github.com/repos/aquasecurity/trivy/releases/latest');
  const data = JSON.parse(body.toString('utf8'));
  if (!data.tag_name) throw new Error('Could not determine latest Trivy version from GitHub API');
  // tag_name is like "v0.72.0" — strip leading 'v'
  return data.tag_name.replace(/^v/, '');
}

/**
 * Extracts a tar.gz or zip archive to the trivy directory.
 * Uses `tar` (available on Linux, macOS, and Windows 10+) which handles both formats.
 * @param {string} archivePath - Path to the downloaded archive.
 * @param {string} ext - 'tar.gz' or 'zip'.
 */
function extractArchive(archivePath, ext) {
  // tar is available on Linux, macOS, and Windows 10+ (bsdtar supports zip)
  const tarFlags = ext === 'tar.gz' ? ['-xzf'] : ['-xf'];
  const result = spawnSync('tar', [...tarFlags, archivePath, '-C', trivyDir], { stdio: 'pipe' });
  if (result.status === 0) return;

  // Fallback: PowerShell Expand-Archive for zip on Windows
  if (ext === 'zip' && process.platform === 'win32') {
    const psPaths = [
      'powershell',
      'C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe',
      'C:\\Program Files\\PowerShell\\7\\pwsh.exe',
    ];
    for (const ps of psPaths) {
      const psResult = spawnSync(ps, [
        '-NoProfile', '-NonInteractive', '-Command',
        `Expand-Archive -Path '${archivePath}' -DestinationPath '${trivyDir}' -Force`
      ], { stdio: 'pipe' });
      if (psResult.status === 0) return;
    }
  }

  throw new Error(`Archive extraction failed (tar exit ${result.status}): ${result.stderr?.toString()?.trim() || 'unknown error'}`);
}

/**
 * Downloads the latest Trivy release from GitHub and extracts it to build/trivy/.
 * @returns {Promise<string>} Path to the extracted Trivy binary.
 */
async function downloadTrivy() {
  console.error('[security:scan] Trivy not found on PATH. Downloading latest from GitHub Releases...');

  // Create build/trivy/ directory
  mkdirSync(trivyDir, { recursive: true });

  // Get latest version
  const version = await getLatestTrivyVersion();
  console.error(`[security:scan]   Latest Trivy version: v${version}`);

  // Determine platform asset
  const { assetTemplate, ext } = getPlatformAsset();
  const asset = assetTemplate.replace('{version}', version);
  const downloadUrl = `https://github.com/aquasecurity/trivy/releases/download/v${version}/${asset}`;
  console.error(`[security:scan]   Asset: ${asset}`);

  // Download to temp file
  const tempArchive = join(tmpdir(), asset);
  console.error(`[security:scan]   Downloading from: ${downloadUrl}`);
  await downloadFile(downloadUrl, tempArchive);
  console.error(`[security:scan]   Download complete. Extracting...`);

  // Extract
  extractArchive(tempArchive, ext);

  // Clean up archive
  try { unlinkSync(tempArchive); } catch { /* ignore */ }

  // Find the trivy binary in the extracted directory
  const exeName = process.platform === 'win32' ? 'trivy.exe' : 'trivy';
  const binPath = join(trivyDir, exeName);

  if (!existsSync(binPath)) {
    // Search for it
    let found = null;
    for (const entry of readdirSync(trivyDir)) {
      const fullPath = join(trivyDir, entry);
      if (statSync(fullPath).isFile() && entry.toLowerCase().startsWith('trivy')) {
        found = fullPath;
        break;
      }
    }
    if (!found) {
      throw new Error(`Trivy binary not found in extracted archive at ${trivyDir}`);
    }
    // Use found path
    const verified = tryTrivy(found);
    if (!verified) {
      throw new Error(`Downloaded Trivy binary at ${found} is not executable`);
    }
    console.error(`[security:scan]   Trivy ready at: ${found}\n`);
    return found;
  }

  // Make executable on Unix
  if (process.platform !== 'win32') {
    try { spawnSync('chmod', ['+x', binPath], { stdio: 'pipe' }); } catch { /* ignore */ }
  }

  const verified = tryTrivy(binPath);
  if (!verified) {
    throw new Error(`Downloaded Trivy binary at ${binPath} is not executable`);
  }

  console.error(`[security:scan]   Trivy ready at: ${binPath}\n`);
  return binPath;
}

// --- Main execution ---

let trivyBin = findTrivyLocal();

if (!trivyBin) {
  try {
    trivyBin = await downloadTrivy();
  } catch (err) {
    console.error('\n[security:scan] Failed to download Trivy automatically.');
    console.error(`[security:scan] Error: ${err.message || err}`);
    console.error('\nYou can install Trivy manually:');
    console.error('  https://github.com/aquasecurity/trivy/releases/latest');
    console.error('\nOr use a package manager:');
    if (process.platform === 'darwin') {
      console.error('  brew install trivy');
    } else if (process.platform === 'win32') {
      console.error('  choco install trivy');
      console.error('  # or: scoop install trivy');
    } else {
      console.error('  curl -sfL https://raw.githubusercontent.com/aquasecurity/trivy/main/contrib/install.sh | sh');
    }
    process.exit(1);
  }
}

// If user passed --format/--output, run Trivy with those; otherwise use defaults
const args = userArgs.length > 0 ? ['fs', '--scanners', 'vuln', ...userArgs, projectRoot] : defaultArgs;

console.log(`[security:scan] Running: ${trivyBin} ${args.join(' ')}\n`);

try {
  execFileSync(trivyBin, args, { stdio: 'inherit', cwd: projectRoot });
  console.log('\n[security:scan] No HIGH/CRITICAL vulnerabilities found.');
  process.exit(0);
} catch (err) {
  // Trivy exits non-zero when vulnerabilities are found (with --exit-code 1)
  if (err.status === 1 || (err.code === 1)) {
    console.error('\n[security:scan] HIGH/CRITICAL vulnerabilities detected. See output above.');
    console.error('[security:scan] Run `npm run security:scan:json` or `:html` for a detailed report.');
    process.exit(1);
  }
  // Other errors (Trivy crash, network issue fetching DB, etc.)
  console.error('\n[security:scan] Trivy scan failed:', err.message || err);
  process.exit(2);
}
