/**
 * Regenerate all application and installer icons from the single square SVG
 * source in assets/android-ui-mcp-server-icon.svg.
 *
 * The script renders PNG files used by Electron and the installer frontend,
 * invokes the Tauri CLI to create the Windows ICO and platform icon set, then
 * copies the generated ICO to the Electron assets directory. Keeping one source
 * image prevents the executable, taskbar, shortcuts and installer from drifting
 * to different branding.
 *
 * Usage:
 *   node scripts/generateIcons.mjs
 */

import { execFileSync } from 'node:child_process';
import { promises as fs } from 'node:fs';
import path from 'node:path';
import sharp from 'sharp';

const ROOT = path.resolve(import.meta.dirname, '..');
const SOURCE = path.join(ROOT, 'assets', 'android-ui-mcp-server-icon.svg');
const ASSET_ICONS = path.join(ROOT, 'assets', 'icons');
const INSTALLER_ASSETS = path.join(ROOT, 'installer', 'src', 'assets');
const TAURI_ICONS = path.join(ROOT, 'installer', 'src-tauri', 'icons');
const TAURI_CLI = path.join(ROOT, 'installer', 'node_modules', '.bin', 'tauri.cmd');

function renderPng(size, destination) {
  return new Promise((resolve, reject) => {
    sharp(SOURCE, { density: 384 })
      .resize(size, size, { fit: 'cover' })
      .png({ compressionLevel: 9 })
      .toFile(destination, (error, info) => {
        if (error) reject(error);
        else resolve(info);
      });
  });
}

async function main() {
  await fs.mkdir(ASSET_ICONS, { recursive: true });
  await fs.mkdir(INSTALLER_ASSETS, { recursive: true });
  await fs.mkdir(TAURI_ICONS, { recursive: true });

  await Promise.all(
    [16, 32, 48, 64, 128, 256, 512].map((size) =>
      renderPng(size, path.join(ASSET_ICONS, `android-ui-mcp-server-${size}.png`)),
    ),
  );

  const masterPng = path.join(ASSET_ICONS, 'android-ui-mcp-server-1024.png');
  await renderPng(1024, masterPng);
  await renderPng(256, path.join(INSTALLER_ASSETS, 'logo.png'));

  if (!(await fs.stat(TAURI_CLI).catch(() => null))) {
    throw new Error(`Tauri CLI not found at ${TAURI_CLI}. Run npm install in installer/.`);
  }

  execFileSync(TAURI_CLI, ['icon', masterPng, '--output', TAURI_ICONS], {
    cwd: path.join(ROOT, 'installer'),
    stdio: 'inherit',
    shell: process.platform === 'win32',
  });

  await fs.copyFile(
    path.join(TAURI_ICONS, 'icon.ico'),
    path.join(ASSET_ICONS, 'android-ui-mcp-server.ico'),
  );
  await fs.copyFile(
    path.join(TAURI_ICONS, 'icon.ico'),
    path.join(TAURI_ICONS, 'android-ui-mcp-server.ico'),
  );
  process.stdout.write('Application and installer icons regenerated successfully.\n');
}

main().catch((error) => {
  console.error('Icon generation failed:', error);
  process.exit(1);
});
