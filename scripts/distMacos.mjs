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
  mkdtempSync,
  readdirSync,
  renameSync,
  rmSync,
} from 'node:fs';
import os from 'node:os';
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

function hdiutil(args) {
  const result = spawnSync('hdiutil', args, { stdio: 'inherit' });
  if (result.status !== 0) {
    throw new Error(`hdiutil ${args.join(' ')} exited with ${result.status}`);
  }
}

/**
 * Remove the `/Applications` drop-link from a built `.dmg`.
 *
 * tauri-bundler always passes `--app-drop-link` to `bundle_dmg`, so every dmg
 * gets the "drag onto /Applications" affordance. That makes sense for a plain
 * app but not for this installer — it is run straight from the mounted dmg
 * and installs the application itself.
 *
 * `UDZO` images are read-only, so: convert → attach → delete symlink →
 * detach → convert back. The original file is replaced only on success.
 */
function stripApplicationsLink(dmgPath) {
  const work = `${dmgPath}.rw.dmg`;
  const out = `${dmgPath}.stripped.dmg`;
  const mountPoint = mkdtempSync(path.join(os.tmpdir(), 'dmg-mount-'));
  let mounted = false;
  try {
    hdiutil(['convert', dmgPath, '-format', 'UDRW', '-o', work]);
    hdiutil(['attach', work, '-nobrowse', '-mountpoint', mountPoint]);
    mounted = true;
    rmSync(path.join(mountPoint, 'Applications'), { force: true });
    hdiutil(['detach', mountPoint]);
    mounted = false;
    hdiutil([
      'convert',
      work,
      '-format',
      'UDZO',
      '-imagekey',
      'zlib-level=9',
      '-o',
      out,
    ]);
    renameSync(out, dmgPath);
  } finally {
    // A mounted image that refuses to detach keeps its mountpoint — leaving
    // the empty temp dir behind is harmless, deleting into a live volume is
    // not.
    const stillMounted =
      mounted &&
      spawnSync('hdiutil', ['detach', mountPoint, '-force'], { stdio: 'ignore' })
        .status !== 0;
    rmSync(work, { force: true });
    rmSync(out, { force: true });
    if (!stillMounted) {
      rmSync(mountPoint, { recursive: true, force: true });
    }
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

  // 1b. Optional stable code signature for the main .app. macOS Local
  //     Network permission binds to the app's *code identity*: an adhoc
  //     signature gets a fresh cdhash on every build, so a granted
  //     permission silently stops matching after reinstall/update —
  //     mDNS multicast and `adb pair`/`connect` then die with
  //     EHOSTUNREACH while the Settings toggle still looks ON. Signing
  //     with a stable Developer ID / Apple Development identity keeps
  //     the identity constant across builds. Set APPLE_SIGNING_IDENTITY
  //     (e.g. "Apple Development: Name (TEAMID)" or a Developer ID
  //     Application cert) to enable.
  const appBundle = path.join(
    ROOT,
    'target',
    'universal-apple-darwin',
    'release',
    'bundle',
    'macos',
    'Android UI MCP Server.app',
  );
  const signingIdentity = process.env.APPLE_SIGNING_IDENTITY;
  if (signingIdentity) {
    if (!existsSync(appBundle)) {
      console.error(`[dist:macos] Cannot sign — app bundle missing: ${appBundle}`);
      process.exit(1);
    }
    run('codesign', ['--force', '--deep', '--sign', signingIdentity, appBundle]);
    run('codesign', ['--verify', '--deep', '--strict', appBundle]);
  } else {
    console.warn(
      '[dist:macos] APPLE_SIGNING_IDENTITY not set — the .app ships adhoc-signed; ' +
        'macOS Local Network permission will silently break after rebuilds/updates.',
    );
  }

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

  // 3b. Sign the Setup .app with the same identity — the online variant
  //     does network I/O and the installed app inherits its launch
  //     context, so a stable identity keeps TCC attribution sane too.
  const appDir = path.join(DMG_DIR, '..', 'macos');
  if (signingIdentity && existsSync(appDir)) {
    for (const app of readdirSync(appDir).filter((name) => name.endsWith('.app'))) {
      run('codesign', ['--force', '--deep', '--sign', signingIdentity, path.join(appDir, app)]);
    }
  }

  // 4. Publish the .dmg into release/ alongside the Windows artifacts.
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
    const dmgPath = path.join(DMG_DIR, dmg);
    console.log(`[dist:macos] removing /Applications drop-link from ${dmg}`);
    stripApplicationsLink(dmgPath);
    copyFileSync(dmgPath, path.join(RELEASE_DIR, dmg));
    console.log(`[dist:macos] ${dmg} → release/`);
  }
  for (const app of apps) {
    console.log(`[dist:macos] ${app} ready at ${path.join(appDir, app)}`);
  }
}

main();
