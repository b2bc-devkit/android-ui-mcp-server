/**
 * Build the macOS "Android UI MCP Server Setup" installer — the .app bundle
 * and .dmg produced by `tauri build` inside installer/ (bundling is enabled
 * on macOS only via installer/src-tauri/tauri.macos.conf.json, which
 * Tauri merges automatically; Windows keeps bundle.active=false and ships
 * the bare .exe).
 *
 * Steps:
 *   1. cargo tauri build --target universal-apple-darwin  (main app .app)
 *   2. node scripts/packageApp.mjs                       (app-package.zip)
 *   3. tauri build --features offline  (installer/)     (Setup .app + .dmg)
 *   4. copy the .dmg into release/
 *
 * Must run on macOS with the aarch64-apple-darwin and
 * x86_64-apple-darwin rustup targets installed (for the universal app).
 */
import { spawnSync } from 'node:child_process';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
} from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');
const INSTALLER_DIR = path.join(ROOT, 'installer');
const INSTALLER_TAURI = path.join(INSTALLER_DIR, 'node_modules', '.bin', 'tauri');
const DMG_DIR = path.join(
  INSTALLER_DIR,
  'src-tauri',
  'target',
  'release',
  'bundle',
  'dmg',
);
const RELEASE_DIR = path.join(ROOT, 'release');

function run(command, args, cwd = ROOT) {
  const result = spawnSync(command, args, { cwd, stdio: 'inherit', shell: false });
  if (result.status !== 0) {
    process.exit(result.status ?? 1);
  }
}

function main() {
  if (process.platform !== 'darwin') {
    console.error('[dist:macos] The macOS installer build must run on macOS.');
    process.exit(1);
  }

  // 1. Main application .app bundle (universal). `cargo tauri build` also
  //    runs the app's beforeBuildCommand (build:ui) first.
  run('cargo', ['tauri', 'build', '--target', 'universal-apple-darwin']);

  // 2. Package the .app + assets into the offline-installer resource zip.
  //    Must run before the installer compile — the zip is embedded via
  //    include_bytes! in extract.rs.
  run(process.execPath, ['scripts/packageApp.mjs']);

  // 3. Installer app. tauri.macos.conf.json enables .app + .dmg bundling
  //    on macOS only; on Windows `tauri build` still emits the bare exe.
  if (!existsSync(INSTALLER_TAURI)) {
    console.error(`[dist:macos] tauri CLI not found at ${INSTALLER_TAURI}`);
    console.error('Run "npm install --prefix installer" first.');
    process.exit(1);
  }
  run(INSTALLER_TAURI, ['build', '--features', 'offline'], INSTALLER_DIR);

  // 4. Publish the .dmg into release/ alongside the Windows artifacts.
  const appDir = path.join(DMG_DIR, '..', 'macos');
  if (!existsSync(DMG_DIR)) {
    console.error(`[dist:macos] No bundle output dir: ${DMG_DIR}`);
    process.exit(1);
  }
  const dmgs = readdirSync(DMG_DIR).filter((name) => name.endsWith('.dmg'));
  const apps = existsSync(appDir)
    ? readdirSync(appDir).filter((name) => name.endsWith('.app'))
    : [];
  if (dmgs.length === 0 && apps.length === 0) {
    console.error(`[dist:macos] No .app/.dmg produced in ${path.join(DMG_DIR, '..')}`);
    process.exit(1);
  }
  mkdirSync(RELEASE_DIR, { recursive: true });
  for (const dmg of dmgs) {
    copyFileSync(path.join(DMG_DIR, dmg), path.join(RELEASE_DIR, dmg));
    console.log(`[dist:macos] ${dmg} → release/`);
  }
  for (const app of apps) {
    console.log(`[dist:macos] ${app} ready at ${path.join(appDir, app)}`);
  }
}

main();
