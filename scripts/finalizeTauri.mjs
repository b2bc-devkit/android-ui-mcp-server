/**
 * Finalize the Tauri installer build — copy the exe to release/ with the
 * expected name, and copy app-package.zip for the online variant.
 *
 * Input:
 *   installer/src-tauri/target/release/android-ui-mcp-installer.exe
 *   release/app-package.zip
 *
 * Output:
 *   release/Android-UI-MCP-Server-Setup-<version>.exe   (offline installer)
 *   release/app-package.zip                              (for online installer)
 *   release/app-package.zip.sha256
 *
 * The naming convention matches what publishScoop.mjs and publishWinget.mjs
 * expect, so those scripts work unchanged after the migration.
 */
import { promises as fs } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');
const TAURI_EXE = path.join(
  ROOT,
  'installer',
  'src-tauri',
  'target',
  'release',
  'android-ui-mcp-installer.exe',
);
const RELEASE_DIR = path.join(ROOT, 'release');

async function main() {
  // Read version from package.json
  const pkg = JSON.parse(await fs.readFile(path.join(ROOT, 'package.json'), 'utf8'));
  const version = pkg.version;

  const destName = `Android-UI-MCP-Server-Setup-${version}.exe`;
  const destPath = path.join(RELEASE_DIR, destName);

  process.stdout.write('=== Finalizing Tauri installer build ===\n');

  // Verify Tauri exe exists
  try {
    await fs.access(TAURI_EXE);
  } catch {
    console.error(`Tauri installer not found at: ${TAURI_EXE}`);
    console.error('Run "npm run dist:tauri:offline" first.');
    process.exit(1);
  }

  // Ensure release/ exists
  await fs.mkdir(RELEASE_DIR, { recursive: true });

  // Copy Tauri exe to release/ with the expected name
  process.stdout.write(`Copying Tauri installer to release/${destName}\n`);
  await fs.copyFile(TAURI_EXE, destPath);

  const sizeMb = Math.round((await fs.stat(destPath)).size / (1024 * 1024));
  process.stdout.write(`  Size: ~${sizeMb} MB\n`);

  // Verify app-package.zip exists (needed for online installer variant)
  const zipPath = path.join(RELEASE_DIR, 'app-package.zip');
  try {
    await fs.access(zipPath);
    process.stdout.write(
      `app-package.zip already in release/ (${Math.round((await fs.stat(zipPath)).size / (1024 * 1024))} MB)\n`,
    );
  } catch {
    process.stdout.write('WARNING: release/app-package.zip not found.\n');
    process.stdout.write(
      '  The online installer variant needs this file uploaded to GitHub Releases.\n',
    );
    process.stdout.write('  Run "npm run package:compress" to generate it.\n');
  }

  process.stdout.write(`\n=== Finalization complete ===\n`);
  process.stdout.write(`  Installer: ${destPath}\n`);
  process.stdout.write(`  Upload to GitHub Release v${version} as asset: ${destName}\n`);
  if (
    await fs
      .access(zipPath)
      .then(() => true)
      .catch(() => false)
  ) {
    process.stdout.write(`  Also upload: app-package.zip (for online installer)\n`);
  }
}

main().catch((err) => {
  console.error('Finalization failed:', err);
  process.exit(1);
});
