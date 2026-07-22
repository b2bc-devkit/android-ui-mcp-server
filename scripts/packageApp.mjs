/**
 * Package the main Tauri application and UI assets into the offline-installer
 * resource zip (`installer/src-tauri/resources/app-package.zip`).
 *
 * The installer extracts this zip into the user's chosen install directory.
 * Expected contents:
 *   - Android UI MCP Server.exe  (the main Tauri app binary)
 *   - ui/dist/                   (React UI static files, used as fallback by axum)
 *
 * Usage:
 *   node scripts/packageApp.mjs [--build]
 *
 * With `--build`, the script first builds the main Tauri app in release mode.
 */
import { spawn } from 'node:child_process';
import { createWriteStream, existsSync, mkdirSync, readdirSync, statSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Archiver as createArchiver } from 'archiver';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');

const APP_EXE = path.join(ROOT, 'target', 'release', 'android-ui-mcp-server.exe');
const UI_DIST = path.join(ROOT, 'ui', 'dist');
const RESOURCES_DIR = path.join(ROOT, 'installer', 'src-tauri', 'resources');
const ZIP_PATH = path.join(RESOURCES_DIR, 'app-package.zip');
const README_FILENAME_RE = /^README(?:\.[a-z]+)?\.md$/;

export { README_FILENAME_RE };

const cliArgs = process.argv.slice(2);
const shouldBuild = cliArgs.includes('--build');

const cargoBin = path.join(os.homedir(), '.cargo', 'bin');
const cargoExe = process.env.CARGO_HOME
  ? path.join(process.env.CARGO_HOME, 'bin', 'cargo.exe')
  : path.join(cargoBin, 'cargo.exe');

function run(cmd, args, cwd) {
  return new Promise((resolve, reject) => {
    const child = spawn(cmd, args, { cwd, stdio: 'inherit' });
    child.on('error', reject);
    child.on('close', (code) => {
      if (code === 0) {
        resolve();
      } else {
        reject(new Error(`${cmd} ${args.join(' ')} exited with code ${code}`));
      }
    });
  });
}

async function main() {
  if ((shouldBuild || !existsSync(APP_EXE)) && !existsSync(cargoExe)) {
    console.error(`cargo.exe not found at: ${cargoExe}`);
    console.error('Install the Rust toolchain via https://rustup.rs/');
    process.exit(1);
  }

  if (shouldBuild || !existsSync(APP_EXE)) {
    if (shouldBuild) {
      console.log('=== Building main Tauri app (release) ===');
    } else {
      console.log(`Main app exe not found at ${APP_EXE}, building...`);
    }
    await run(cargoExe, ['build', '--release', '-p', 'android-ui-mcp-server-app'], ROOT);
  }

  if (!existsSync(APP_EXE)) {
    console.error(`Main app exe still missing after build: ${APP_EXE}`);
    process.exit(1);
  }
  if (!existsSync(UI_DIST)) {
    console.error(`UI dist not found: ${UI_DIST}. Run "npm run build:ui" first.`);
    process.exit(1);
  }

  mkdirSync(RESOURCES_DIR, { recursive: true });

  console.log('=== Packaging app for offline installer ===');
  console.log(`  App: ${APP_EXE}`);
  console.log(`  UI:  ${UI_DIST}`);
  console.log(`  Out: ${ZIP_PATH}`);

  const output = createWriteStream(ZIP_PATH);
  const archive = new createArchiver('zip', { zlib: { level: 9 } });

  archive.on('warning', (err) => {
    console.warn(`Archiver warning: ${err.message}`);
  });

  const archiveDone = new Promise((resolve, reject) => {
    archive.on('error', reject);
    output.on('close', resolve);
    output.on('error', reject);
  });

  archive.pipe(output);
  archive.file(APP_EXE, { name: 'Android UI MCP Server.exe' });
  archive.directory(UI_DIST, 'ui/dist');
  archive.directory(path.join(ROOT, 'docs'), 'docs');
  for (const file of readdirSync(ROOT).filter((name) => README_FILENAME_RE.test(name))) {
    archive.file(path.join(ROOT, file), { name: file });
  }

  await archive.finalize();
  await archiveDone;

  const size = statSync(ZIP_PATH).size;
  console.log(`\nCreated ${ZIP_PATH} (${(size / 1024 / 1024).toFixed(2)} MB)`);
}

// Run main only when invoked directly (not when imported by tests).
const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main().catch((err) => {
    console.error('Packaging failed:', err);
    process.exit(1);
  });
}
