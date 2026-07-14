#!/usr/bin/env node

/**
 * npm publish wrapper for android-mcp-server.
 *
 * Reads the current version from package.json, builds the project, previews
 * what will be published with `npm pack --dry-run`, and then publishes to the
 * npm registry with `--access public`.
 *
 * Usage:
 *   npm run publish:npm                 # build, preview, then publish
 *   npm run publish:npm -- --dry-run    # build + preview only, no publish
 *   node scripts/publish-npm.mjs
 *   node scripts/publish-npm.mjs --dry-run
 *
 * Prerequisites:
 *   - `npm login` (you must be authenticated as the package owner)
 *   - version bumped in package.json (a version that already exists on the
 *     registry will be rejected by npm)
 *
 * Exit codes:
 *   0 - published (or dry-run completed) successfully
 *   1 - preflight or publish failure
 */

import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execa } from 'execa';

const __dirname = dirname(fileURLToPath(import.meta.url));
const projectRoot = resolve(__dirname, '..');
const pkgPath = resolve(projectRoot, 'package.json');

const NPM_NEEDAUTH_RE = /ENEEDAUTH|not logged in|code ENEEDAUTH/i;
const NPM_PUBLISH_CONFLICT_RE = /EPUBLISHCONFLICT|cannot publish over|already exists|code E403/i;

const TAG = '[npm-publish]';
const isDryRun = process.argv.slice(2).includes('--dry-run');

/**
 * Logs a status message with the [npm-publish] prefix.
 * @param  {...any} args - Values to print.
 */
function log(...args) {
  console.log(TAG, ...args);
}

/**
 * Reads and parses package.json.
 * @returns {{name: string, version: string, files?: string[], bin?: Record<string,string>}}
 */
function readPackage() {
  const raw = readFileSync(pkgPath, 'utf8');
  return JSON.parse(raw);
}

/**
 * Runs a command in the project root, inheriting stdio so output streams live.
 * @param {string} command - The command to run.
 * @param {string[]} [args=[]] - Arguments to pass.
 * @param {import('execa').Options} [options={}] - Extra execa options.
 */
async function run(command, args = [], options = {}) {
  // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
  await execa(command, args, {
    cwd: projectRoot,
    stdio: 'inherit',
    ...options,
  });
}

async function main() {
  const pkg = readPackage();
  log(`Package: ${pkg.name}`);
  log(`Version: ${pkg.version}`);

  if (isDryRun) {
    log('Dry-run mode enabled — nothing will be published.');
  }

  // 1. Build so dist/ is up to date.
  log('Building project (npm run build)...');
  try {
    await run('npm', ['run', 'build']);
  } catch (err) {
    log('Build failed. Aborting.');
    if (err.exitCode !== undefined) console.error(err.message);
    process.exit(1);
  }

  // 2. Preview what will be published.
  log('Previewing package contents (npm pack --dry-run)...');
  try {
    await run('npm', ['pack', '--dry-run']);
  } catch (err) {
    log('npm pack --dry-run failed. Aborting.');
    console.error(err.message);
    process.exit(1);
  }

  if (isDryRun) {
    log('Dry run complete. No publish performed.');
    return;
  }

  // 3. Publish.
  log(`Publishing ${pkg.name}@${pkg.version} to npm (--access public)...`);
  try {
    await run('npm', ['publish', '--access', 'public']);
  } catch (err) {
    const stderr = (err.stderr || err.message || '').toString();
    // Common, recoverable failures — surface a clear hint.
    if (NPM_NEEDAUTH_RE.test(stderr)) {
      log('You are not logged in to npm. Run `npm login` first, then retry.');
    } else if (NPM_PUBLISH_CONFLICT_RE.test(stderr)) {
      log(`Version ${pkg.version} already exists on the registry (or was rejected).`);
      log('Bump the version in package.json before publishing again.');
    } else {
      log('npm publish failed.');
    }
    console.error(stderr.trim() || err.shortMessage || err.message);
    process.exit(1);
  }

  log(`Published ${pkg.name}@${pkg.version} successfully.`);
  log('Install with:  npm install -g android-mcp-server');
  log('       or use: npx android-mcp-server');
}

main().catch((err) => {
  log('Unexpected error.');
  console.error(err);
  process.exit(1);
});
