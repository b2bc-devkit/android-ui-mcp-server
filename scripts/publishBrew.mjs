#!/usr/bin/env node
/**
 * Update the private b2bc-devkit Homebrew tap for the current package version.
 *
 * Expects release/Android-UI-MCP-Server-<version>-macos-universal.tar.gz to
 * exist (run `npm run dist:macos` first). Writes
 * Formula/android-ui-mcp-server.rb in a local checkout of
 * b2bc-devkit/homebrew-tap and, unless --no-push is passed, commits and
 * pushes it.
 *
 * The tap previously shipped a cask installing the `.app` bundle. Cask
 * installs propagate macOS quarantine onto the executables, which made
 * unsigned binaries hang in dyld when spawned directly (including
 * `android-mcp-proxy` launched by AI clients). Formulas do not get
 * quarantined, so distribution moved to bare binaries in a formula; the
 * legacy cask file is removed from the tap on publish.
 *
 * Usage:
 *   node scripts/publishBrew.mjs --tap-dir /path/to/homebrew-tap
 *   node scripts/publishBrew.mjs --tap-dir /path/to/homebrew-tap --no-push
 */
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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
const formula = `class AndroidUiMcpServer < Formula
  desc "Android MCP server with UI automation, WebView support, OCR and image recognition"
  homepage "https://github.com/b2bc-devkit/android-ui-mcp-server"
  version "${version}"
  license "GPL-3.0-or-later"
  url "${releaseUrl(version, assetName)}"
  sha256 "${sha256}"

  def install
    bin.install "android-ui-mcp-server"
    bin.install "android-mcp-proxy"
  end

  def caveats
    <<~EOS
      Migrating from the retired cask? Uninstall it first:
        brew uninstall --cask android-ui-mcp-server

      Start the tray app now and at login:
        brew services start android-ui-mcp-server
    EOS
  end

  service do
    run [opt_bin/"android-ui-mcp-server"]
    keep_alive true
    log_path var/"log/android-ui-mcp-server.log"
    error_log_path var/"log/android-ui-mcp-server.log"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/android-mcp-proxy --version")
  end
end
`;
const formulaDir = path.join(tapDir, 'Formula');
mkdirSync(formulaDir, { recursive: true });
const formulaPath = path.join(formulaDir, 'android-ui-mcp-server.rb');
writeFileSync(formulaPath, formula);
console.log(`[brew-publish] wrote ${formulaPath}`);
console.log(`[brew-publish] version ${version}, sha256 ${sha256}`);

// The cask is superseded by the formula — drop it so `brew info` and
// upgrades stop resolving to the quarantined `.app` installation. The
// private download strategy is dead weight since the repositories went
// public.
for (const obsolete of [
  path.join(tapDir, 'Casks', 'android-ui-mcp-server.rb'),
  path.join(tapDir, 'lib', 'github_private_release_download_strategy.rb'),
]) {
  if (existsSync(obsolete)) {
    rmSync(obsolete);
    console.log(`[brew-publish] removed obsolete ${path.basename(obsolete)}`);
  }
}

if (push) {
  const commitName = process.env.BREW_TAP_COMMIT_NAME || 'Marcin Uliasz';
  const commitEmail = process.env.BREW_TAP_COMMIT_EMAIL || 'marcin.uliasz@pm.me';
  const run = (cmd, cmdArgs) => execFileSync(cmd, cmdArgs, { cwd: tapDir, stdio: 'inherit' });
  run('git', ['add', 'Formula/android-ui-mcp-server.rb', 'README.md']);
  // The obsolete files vanish from both worktree and index once their
  // removal is published, and `git add` rejects a pathspec matching nothing —
  // `git rm --cached --ignore-unmatch` covers every state instead.
  run('git', ['rm', '-q', '--cached', '--ignore-unmatch', 'Casks/android-ui-mcp-server.rb', 'lib/github_private_release_download_strategy.rb']);
  const status = execFileSync('git', ['status', '--porcelain'], { cwd: tapDir, encoding: 'utf8' });
  if (status.trim() === '') {
    console.log('[brew-publish] tap already up to date.');
  } else {
    run('git', ['-c', `user.name=${commitName}`, '-c', `user.email=${commitEmail}`, 'commit', '-m', `android-ui-mcp-server ${version}`]);
    run('git', ['push', 'origin', 'main']);
    console.log('[brew-publish] pushed tap update.');
  }
}
