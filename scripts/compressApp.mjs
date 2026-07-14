/**
 * Compress the packaged Electron app into a zip archive.
 *
 * Input:  release/app-packaged/Android UI MCP Server-win32-x64/
 * Output: release/app-package.zip
 *         release/app-package.zip.sha256
 *
 * The zip is embedded as a Tauri resource in the offline installer, or
 * downloaded from GitHub Releases by the online installer. The Tauri
 * installer's Rust backend extracts it to the user-chosen install path.
 *
 * Compression: store (no compression) for speed during dev builds.
 * For production, use --compress flag to enable deflate.
 */

import { createHash } from 'node:crypto';
import { createReadStream, createWriteStream, promises as fs } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';

const require = createRequire(import.meta.url);
const archiver = require('archiver');

const ROOT = path.resolve(import.meta.dirname, '..');
const APP_DIR = path.join(ROOT, 'release', 'app-packaged', 'Android UI MCP Server-win32-x64');
const OUT_ZIP = path.join(ROOT, 'release', 'app-package.zip');
const OUT_SHA = path.join(ROOT, 'release', 'app-package.zip.sha256');
const TAURI_RESOURCE_ZIP = path.join(
  ROOT,
  'installer',
  'src-tauri',
  'resources',
  'app-package.zip',
);

const args = process.argv.slice(2);
const useCompression = args.includes('--compress');

async function main() {
  process.stdout.write('=== Compressing packaged app to zip ===\n');

  // Verify input exists
  try {
    await fs.access(APP_DIR);
  } catch {
    console.error(`Packaged app not found at: ${APP_DIR}`);
    console.error('Run "npm run package:electron" first.');
    process.exit(1);
  }

  // Remove old output
  await fs.rm(OUT_ZIP, { force: true });
  await fs.rm(OUT_SHA, { force: true });

  const compressionLevel = useCompression ? 9 : 0; // 0 = store, 9 = max deflate
  process.stdout.write(
    `  Compression: ${useCompression ? 'deflate (level 9)' : 'store (no compression)'}\n`,
  );

  await new Promise((resolve, reject) => {
    const output = createWriteStream(OUT_ZIP);
    const archive = new archiver.ZipArchive({
      zlib: { level: compressionLevel },
    });

    output.on('close', () => {
      process.stdout.write(`  Archive: ${archive.pointer()} bytes\n`);
      resolve();
    });

    output.on('error', reject);
    archive.on('error', reject);

    archive.pipe(output);

    // Add the app directory contents at the archive root.
    // The installer extracts to the user-chosen path, so the zip should
    // contain the app files directly (not nested under a top-level dir).
    archive.directory(APP_DIR, false);

    archive.finalize();
  });

  // Compute SHA256
  const hash = createHash('sha256');
  await new Promise((resolve, reject) => {
    const stream = createReadStream(OUT_ZIP);
    stream.on('data', (chunk) => hash.update(chunk));
    stream.on('end', () => resolve());
    stream.on('error', reject);
  });

  const sha256 = hash.digest('hex');
  await fs.writeFile(OUT_SHA, `${sha256}  app-package.zip\n`, 'utf8');

  // Keep the embedded offline-installer resource synchronized with the archive
  // that was just produced. Without this copy, Tauri would silently embed a
  // stale package left over from a previous build.
  await fs.mkdir(path.dirname(TAURI_RESOURCE_ZIP), { recursive: true });
  await fs.copyFile(OUT_ZIP, TAURI_RESOURCE_ZIP);

  const sizeMb = Math.round((await fs.stat(OUT_ZIP)).size / (1024 * 1024));
  process.stdout.write(`\n=== Compression complete ===\n`);
  process.stdout.write(`  Output: ${OUT_ZIP}\n`);
  process.stdout.write(`  Size: ~${sizeMb} MB\n`);
  process.stdout.write(`  SHA256: ${sha256}\n`);
  process.stdout.write(`  Tauri resource: ${TAURI_RESOURCE_ZIP}\n`);
}

main().catch((err) => {
  console.error('Compression failed:', err);
  process.exit(1);
});
