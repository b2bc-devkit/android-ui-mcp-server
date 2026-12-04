#!/usr/bin/env node
/**
 * Update the private b2bc-devkit Homebrew tap for the current package version.
 *
 * Expects release/Android-UI-MCP-Server-<version>-universal.zip to exist
 * (run `npm run dist:macos` first). Writes Casks/android-ui-mcp-server.rb in
 * a local checkout of b2bc-devkit/homebrew-tap and, unless --no-push is
 * passed, commits and pushes it.
 *
 * Usage:
 *   node scripts/publishBrew.mjs --tap-dir /path/to/homebrew-tap
 *   node scripts/publishBrew.mjs --tap-dir /path/to/homebrew-tap --no-push
 */
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { macosAssetName, releaseUrl } from './projectInfo.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const tapFlag = args.indexOf('--tap-dir');
const tapDir = tapFlag === -1 ? process.env.BREW_TAP_DIR : args[tapFlag + 1];
const push = !args.includes('--no-push');

if (!tapDir) {
  throw new Error('Pass --tap-dir <homebrew-tap checkout> or set BREW_TAP_DIR.');
}
const version = JSON.parse(readFileSync(path.join(ROOT, 'package.json'), 'utf8')).version;
const assetName = macosAssetName(version);
const assetPath = path.join(ROOT, 'release', assetName);
if (!existsSync(assetPath)) {
  throw new Error(`Release asset missing: ${assetPath}. Run npm run dist:macos first.`);
}
const sha256 = createHash('sha256').update(readFileSync(assetPath)).digest('hex');
const cask = `require_relative "../lib/github_private_release_download_strategy"

cask "android-ui-mcp-server" do
  version "${version}"
  sha256 "${sha256}"

  url "${releaseUrl(version, assetName)}", using: GitHubPrivateReleaseDownloadStrategy
  name "Android UI MCP Server"
  desc "Android MCP server with UI automation, WebView support, OCR and image recognition"
  homepage "https://github.com/b2bc-devkit/android-ui-mcp-server"

  app "Android UI MCP Server.app"
  binary "android-mcp-proxy"

  zap trash: [
    "~/.android-mcp-server",
    "~/Library/Application Support/AndroidMCPServer",
    "~/Library/Application Support/com.androidmcp.uiserver",
    "~/Library/Caches/com.androidmcp.uiserver",
    "~/Library/Preferences/com.androidmcp.uiserver.plist",
    "~/Library/Saved Application State/com.androidmcp.uiserver.savedState",
  ]
end
`;
const casksDir = path.join(tapDir, 'Casks');
mkdirSync(casksDir, { recursive: true });
const caskPath = path.join(casksDir, 'android-ui-mcp-server.rb');
writeFileSync(caskPath, cask);
console.log(`[brew-publish] wrote ${caskPath}`);
console.log(`[brew-publish] version ${version}, sha256 ${sha256}`);

if (push) {
  const commitName = process.env.BREW_TAP_COMMIT_NAME || 'Marcin Uliasz';
  const commitEmail = process.env.BREW_TAP_COMMIT_EMAIL || 'marcin.uliasz@pm.me';
  const run = (cmd, cmdArgs) => execFileSync(cmd, cmdArgs, { cwd: tapDir, stdio: 'inherit' });
  run('git', ['add', 'Casks/android-ui-mcp-server.rb', 'lib/github_private_release_download_strategy.rb', 'README.md']);
  const status = execFileSync('git', ['status', '--porcelain'], { cwd: tapDir, encoding: 'utf8' });
  if (status.trim() === '') {
    console.log('[brew-publish] tap already up to date.');
  } else {
    run('git', ['-c', `user.name=${commitName}`, '-c', `user.email=${commitEmail}`, 'commit', '-m', `android-ui-mcp-server ${version}`]);
    run('git', ['push', 'origin', 'main']);
    console.log('[brew-publish] pushed tap update.');
  }
}
