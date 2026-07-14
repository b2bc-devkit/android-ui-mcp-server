/**
 * Package the Electron app without electron-builder.
 *
 * Replaces electron-builder's `dir`/`nsis` target. Uses @electron/packager
 * for the Electron binary skeleton only, then manually copies the app source
 * (with filtering) and creates the asar archive with selective unpacking.
 *
 * Output: release/app-packaged/Android UI MCP Server-win32-x64/
 *
 * Structure:
 *   Android UI MCP Server.exe          (Electron binary)
 *   resources/
 *     app.asar                         (packed source — Electron reads natively)
 *     app.asar.unpacked/               (files plain Node.js needs at runtime)
 *       dist/**, ui/dist/**, node_modules/**, electron/**, assets/icons/**, package.json
 *   locales/en-US.pak                  (only en-US, others deleted)
 */

import { exec as execCb } from 'node:child_process';
import { promises as fs } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { promisify } from 'node:util';
import { packager } from '@electron/packager';

const require = createRequire(import.meta.url);
const asar = require('@electron/asar');
const execAsync = promisify(execCb);

const ROOT = path.resolve(import.meta.dirname, '..');
const OUT_DIR = path.join(ROOT, 'release', 'app-packaged');
const APP_NAME = 'Android UI MCP Server';

// asarUnpack globs — identical to electron-builder.yml's asarUnpack section.
const ASAR_UNPACK_PATTERNS = [
  'dist/**',
  'ui/dist/**',
  'node_modules/**',
  'electron/**',
  'assets/icons/**',
  'package.json',
];

// Top-level entries to include in the app source.
const APP_SOURCE_ENTRIES = [
  'dist',
  'ui/dist',
  'electron',
  'assets/icons',
  'package.json',
  'node_modules',
];

// Ignore patterns for node_modules pruning — identical to electron-builder.yml.
const NODE_MODULES_IGNORE = [
  /node_modules\/.*\.(test|spec)\.(js|ts)(\.map)?$/,
  /node_modules\/.*\.map$/,
  /node_modules\/.*\.md$/,
  /node_modules\/.*\.markdown$/,
  /node_modules\/.*\/\.github\/.*/,
  /node_modules\/.*\/docs\/.*/,
  /node_modules\/.*\/test\/.*/,
  /node_modules\/.*\/tests\/.*/,
  /node_modules\/.*\/__tests__\/.*/,
];

/**
 * Prune non-en-US locale .pak files (electron-builder: electronLanguages: [en-US]).
 */
async function pruneLocales(appDir) {
  const localesDir = path.join(appDir, 'locales');
  try {
    const entries = await fs.readdir(localesDir);
    const toDelete = entries.filter((f) => f !== 'en-US.pak');
    await Promise.all(toDelete.map((f) => fs.unlink(path.join(localesDir, f))));
    process.stdout.write(`  Pruned ${toDelete.length} non-en-US locale files\n`);
  } catch {
    // No locales dir
  }
}

/**
 * Check if a relative path should be ignored (excluded from the package).
 */
function shouldIgnore(relPath) {
  const normalized = relPath.replace(/\\/g, '/');
  if (NODE_MODULES_IGNORE.some((re) => re.test(normalized))) return true;
  return false;
}

/**
 * Recursively copy a directory with filtering.
 * Uses fs.cp with filter for efficiency (Node 16.7+).
 */
async function copyDirFiltered(src, dest) {
  await fs.cp(src, dest, {
    recursive: true,
    filter: (srcPath) => {
      const relPath = path.relative(ROOT, srcPath).replace(/\\/g, '/');
      if (relPath === '') return true; // Root of copy
      return !shouldIgnore(relPath);
    },
    force: true,
  });
}

/**
 * Stage the app source into a temporary directory, then create asar from it.
 * This avoids @electron/packager's node_modules copy issues on Windows.
 *
 * To exclude devDependencies, we copy package.json + package-lock.json to the
 * staging dir, run `npm ci --omit=dev` to install only production deps, then
 * remove the lock file. This is faster than copying all of node_modules and
 * pruning.
 */
async function stageAndCreateAsar(resourcesDir) {
  const stagingDir = path.join(OUT_DIR, '.asar-staging');
  await fs.rm(stagingDir, { recursive: true, force: true });
  await fs.mkdir(stagingDir, { recursive: true });

  process.stdout.write('  Staging app source files...\n');
  // Copy non-node_modules source files first
  const entriesToCopy = APP_SOURCE_ENTRIES.filter((e) => e !== 'node_modules');
  await Promise.all(
    entriesToCopy.map(async (entry) => {
      const src = path.join(ROOT, entry);
      try {
        await fs.access(src);
      } catch {
        process.stdout.write(`    SKIP (not found): ${entry}\n`);
        return;
      }
      const dest = path.join(stagingDir, entry);
      const stat = await fs.stat(src);
      if (stat.isDirectory()) {
        await copyDirFiltered(src, dest);
      } else {
        await fs.copyFile(src, dest);
      }
    }),
  );

  // Install only production dependencies in the staging dir.
  // This is much smaller than copying all node_modules (which includes
  // electron, electron-builder, vite, typescript, etc.).
  process.stdout.write('  Installing production dependencies (npm ci --omit=dev)...\n');
  await fs.copyFile(
    path.join(ROOT, 'package-lock.json'),
    path.join(stagingDir, 'package-lock.json'),
  );
  // Temporarily set main to dist/index.js for npm ci (it needs a valid package.json)
  // The extraMetadata.main = electron/launcher.cjs is applied by packager already.
  const pkgJson = JSON.parse(await fs.readFile(path.join(stagingDir, 'package.json'), 'utf8'));
  // Keep main as-is (dist/index.js) for npm; the asar's package.json will be
  // overridden by extraMetadata in the Electron binary's package.json.
  // Actually, the packager already wrote the extraMetadata to the binary's
  // package.json. The asar's package.json just needs to be valid for Node.js
  // module resolution at runtime.
  // Set main to electron/launcher.cjs (what Electron loads)
  pkgJson.main = 'electron/launcher.cjs';
  // Remove devDependencies so npm ci doesn't try to install them
  // Remove devDependencies so npm ci doesn't try to install them.
  // biome-ignore lint/performance/noDelete: need to remove key from existing object
  delete pkgJson.devDependencies;
  await fs.writeFile(
    path.join(stagingDir, 'package.json'),
    JSON.stringify(pkgJson, null, 2),
    'utf8',
  );

  const { stderr } = await execAsync(
    'npm ci --omit=dev --no-audit --no-fund --ignore-scripts',
    {
      cwd: stagingDir,
      timeout: 120000,
    },
  );
  if (stderr) process.stderr.write(stderr);

  // Remove package-lock.json from staging (not needed at runtime)
  await fs.rm(path.join(stagingDir, 'package-lock.json'), { force: true });

  // Create asar with selective unpacking
  const asarPath = path.join(resourcesDir, 'app.asar');
  const unpackGlobs = `{${ASAR_UNPACK_PATTERNS.join(',')}}`;

  process.stdout.write('  Creating app.asar with selective unpacking...\n');
  await asar.createPackageWithOptions(stagingDir, asarPath, {
    unpack: unpackGlobs,
  });

  // Cleanup staging
  await fs.rm(stagingDir, { recursive: true, force: true });

  // Verify unpacked dir
  const unpackedDir = path.join(resourcesDir, 'app.asar.unpacked');
  try {
    await fs.access(unpackedDir);
    process.stdout.write('  app.asar + app.asar.unpacked/ created\n');
  } catch {
    process.stdout.write('  WARNING: app.asar.unpacked/ was not created\n');
  }
}

/**
 * Build ignore predicate for @electron/packager that allows only the files
 * needed for validation (package.json + main entry point). Everything else
 * is staged manually afterwards with asar creation.
 */
const BACKSLASH_RE = /\\/g;
const LEADING_SLASH_RE = /^\.?\//;

function makeValidationIgnorePredicate() {
  const ALLOW_FOR_VALIDATION = ['package.json', 'electron/launcher.cjs', 'dist/index.js'];
  return (file) => {
    const normalized = file.replace(BACKSLASH_RE, '/').replace(LEADING_SLASH_RE, '');
    if (normalized === '') return false;
    // Allow exact matches and their parent directories
    if (ALLOW_FOR_VALIDATION.includes(normalized)) return false;
    if (ALLOW_FOR_VALIDATION.some((p) => p.startsWith(`${normalized}/`))) return false;
    return true;
  };
}

async function getDirSizeMb(dir) {
  let total = 0;
  async function walk(d) {
    const entries = await fs.readdir(d, { withFileTypes: true });
    await Promise.all(
      entries.map(async (e) => {
        const p = path.join(d, e.name);
        if (e.isDirectory()) {
          await walk(p);
        } else {
          const stat = await fs.stat(p);
          total += stat.size;
        }
      }),
    );
  }
  await walk(dir);
  return Math.round(total / (1024 * 1024));
}

async function main() {
  process.stdout.write('=== Packaging Electron app (no electron-builder) ===\n');

  await fs.rm(OUT_DIR, { recursive: true, force: true });
  await fs.mkdir(OUT_DIR, { recursive: true });

  // Step 1: @electron/packager — Electron binary skeleton only.
  // Ignore everything except package.json (packager needs it to validate).
  // We stage the real app source + asar manually afterwards.
  process.stdout.write('Step 1: @electron/packager (Electron binary skeleton)\n');
  const appPaths = await packager({
    dir: ROOT,
    name: APP_NAME,
    platform: 'win32',
    arch: 'x64',
    out: OUT_DIR,
    icon: path.join(ROOT, 'assets', 'icons', 'android-ui-mcp-server.ico'),
    asar: false,
    overwrite: true,
    extraMetadata: {
      main: 'electron/launcher.cjs',
    },
    // Ignore everything except package.json and the main entry point.
    // Packager validates that both exist before packaging. We stage the
    // real app source (with asar) manually afterwards.
    // Must allow parent directories too (if /dist is ignored, /dist/index.js
    // is never visited).
    ignore: makeValidationIgnorePredicate(),
    prune: false,
  });

  const appDir = appPaths[0];
  process.stdout.write(`  Packaged to: ${appDir}\n`);

  // Step 2: Prune non-en-US locales
  process.stdout.write('Step 2: Pruning non-en-US locale .pak files\n');
  await pruneLocales(appDir);

  // Step 3: Remove default app/ dir, stage app source, create asar
  process.stdout.write('Step 3: Staging app source + creating asar with unpack\n');
  const resourcesDir = path.join(appDir, 'resources');
  const defaultAppDir = path.join(resourcesDir, 'app');
  await fs.rm(defaultAppDir, { recursive: true, force: true });
  await stageAndCreateAsar(resourcesDir);

  // Step 4: Report
  const sizeMb = await getDirSizeMb(appDir);
  process.stdout.write(`\n=== Packaging complete ===\n`);
  process.stdout.write(`  Output: ${appDir}\n`);
  process.stdout.write(`  Size: ~${sizeMb} MB\n`);
}

main().catch((err) => {
  console.error('Packaging failed:', err);
  process.exit(1);
});
