#!/usr/bin/env node
/**
 * Update the b2bc-devkit Scoop bucket for the current package version.
 *
 * Expects release/Android-UI-MCP-Server-<version>-windows-x64.zip to exist
 * (run `npm run dist:windows` on Windows first, or download the asset from
 * the GitHub release). Writes bucket/android-ui-mcp-server.json in a local
 * checkout of b2bc-devkit/scoop-bucket and, unless --no-push is passed,
 * commits and pushes it.
 *
 * Usage:
 *   node scripts/publishScoop.mjs --bucket-dir /path/to/scoop-bucket
 *   node scripts/publishScoop.mjs --bucket-dir /path/to/scoop-bucket --no-push
 *   node scripts/publishScoop.mjs --bucket-dir /path/to/scoop-bucket --from-release
 *
 * --from-release downloads the asset from the GitHub release instead of
 * using the local release/ directory — used by CI, where the Windows build
 * job runs on a Windows runner but the publish step runs cross-platform.
 */
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { releaseUrl, windowsAssetName } from './projectInfo.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const bucketFlag = args.indexOf('--bucket-dir');
const bucketDir = bucketFlag === -1 ? process.env.SCOOP_BUCKET_DIR : args[bucketFlag + 1];
const push = !args.includes('--no-push');
const fromRelease = args.includes('--from-release');

if (!bucketDir) {
  throw new Error('Pass --bucket-dir <scoop-bucket checkout> or set SCOOP_BUCKET_DIR.');
}
const version = JSON.parse(readFileSync(path.join(ROOT, 'package.json'), 'utf8')).version;
const assetName = windowsAssetName(version);
const url = releaseUrl(version, assetName);

async function assetBytes() {
  const localPath = path.join(ROOT, 'release', assetName);
  if (!fromRelease && existsSync(localPath)) {
    return readFileSync(localPath);
  }
  // `gh release download` handles authentication uniformly for private and
  // public repositories; piping through stdout keeps the asset out of the
  // filesystem race with other jobs.
  const bytes = execFileSync(
    'gh',
    ['release', 'download', `v${version}`, '--repo', 'b2bc-devkit/android-ui-mcp-server', '--pattern', assetName, '--output', '-', '--clobber'],
    { cwd: ROOT, maxBuffer: 128 * 1024 * 1024 },
  );
  return bytes;
}

const sha256 = createHash('sha256').update(await assetBytes()).digest('hex');
// The manifest follows the ScoopInstaller/Extras layout so it can be
// submitted upstream without reformatting: `architecture.64bit` url/hash
// blocks, bare hex digests and the Extras field ordering (notes right after
// license, checkver/autoupdate closing the file).
const manifest = {
  version,
  description:
    'Android MCP server with UI automation, WebView support, OCR and image recognition',
  homepage: 'https://github.com/b2bc-devkit/android-ui-mcp-server',
  license: 'GPL-3.0-or-later',
  notes: [
    'Requires the WebView2 Runtime (preinstalled on Windows 11 and most Windows 10 systems).',
    'Start the tray app from the Start Menu shortcut, then point your MCP client at android-mcp-proxy.',
  ],
  architecture: {
    '64bit': {
      url,
      hash: sha256,
    },
  },
  // The proxy shim is what AI clients spawn; users usually reference the
  // absolute path under the version-stable `current` junction instead, which
  // the app writes into MCP client configuration itself.
  bin: 'android-mcp-proxy.exe',
  shortcuts: [['android-ui-mcp-server.exe', 'Android UI MCP Server']],
  checkver: {
    github: 'https://github.com/b2bc-devkit/android-ui-mcp-server',
  },
  autoupdate: {
    architecture: {
      '64bit': {
        url: 'https://github.com/b2bc-devkit/android-ui-mcp-server/releases/download/v$version/Android-UI-MCP-Server-$version-windows-x64.zip',
      },
    },
  },
};
const bucketSubdir = path.join(bucketDir, 'bucket');
mkdirSync(bucketSubdir, { recursive: true });
const manifestPath = path.join(bucketSubdir, 'android-ui-mcp-server.json');
writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 4)}\n`);
console.log(`[scoop-publish] wrote ${manifestPath}`);
console.log(`[scoop-publish] version ${version}, sha256 ${sha256}`);

if (push) {
  const commitName = process.env.SCOOP_BUCKET_COMMIT_NAME || process.env.BREW_TAP_COMMIT_NAME || 'Marcin Uliasz';
  const commitEmail = process.env.SCOOP_BUCKET_COMMIT_EMAIL || process.env.BREW_TAP_COMMIT_EMAIL || 'marcin.uliasz@pm.me';
  const run = (cmd, cmdArgs) => execFileSync(cmd, cmdArgs, { cwd: bucketDir, stdio: 'inherit' });
  run('git', ['add', 'bucket/android-ui-mcp-server.json', 'README.md']);
  const status = execFileSync('git', ['status', '--porcelain'], { cwd: bucketDir, encoding: 'utf8' });
  if (status.trim() === '') {
    console.log('[scoop-publish] bucket already up to date.');
  } else {
    run('git', ['-c', `user.name=${commitName}`, '-c', `user.email=${commitEmail}`, 'commit', '-m', `android-ui-mcp-server ${version}`]);
    run('git', ['push', 'origin', 'main']);
    console.log('[scoop-publish] pushed bucket update.');
  }
}
