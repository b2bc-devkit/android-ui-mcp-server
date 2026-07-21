import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, createWriteStream, existsSync, mkdirSync, rmSync } from 'node:fs';
import { get } from 'node:https';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const INSTALL_RUST_TOOLS = !process.argv.includes('--skip-rust-tools');
const SKIP_RUST = process.argv.includes('--skip-rust');

function log(message) {
  console.log(`[setup:all] ${message}`);
}

function fail(message) {
  console.error(`[setup:all] ERROR: ${message}`);
  process.exit(1);
}

function hasCommand(command) {
  try {
    execFileSync(process.platform === 'win32' ? 'where' : 'which', [command], {
      stdio: 'ignore',
    });
    return true;
  } catch {
    return false;
  }
}

function run(command, args, cwd = ROOT) {
  log(`Running ${command} ${args.join(' ')}`);
  const result = spawnSync(command, args, {
    cwd,
    stdio: 'inherit',
    shell: false,
  });
  if (result.status !== 0) {
    fail(`Command failed with exit code ${result.status}: ${command} ${args.join(' ')}`);
  }
}

function addCargoBinToPath() {
  const cargoBin = path.join(os.homedir(), '.cargo', 'bin');
  const currentPath = process.env.PATH ?? '';
  if (existsSync(cargoBin) && !currentPath.split(path.delimiter).includes(cargoBin)) {
    process.env.PATH = `${cargoBin}${path.delimiter}${currentPath}`;
  }
}

function rustupTarget() {
  const platform = process.platform;
  const arch = process.arch;
  if (platform === 'win32' && arch === 'x64') return 'x86_64-pc-windows-msvc';
  if (platform === 'win32' && arch === 'arm64') return 'aarch64-pc-windows-msvc';
  if (platform === 'darwin' && arch === 'x64') return 'x86_64-apple-darwin';
  if (platform === 'darwin' && arch === 'arm64') return 'aarch64-apple-darwin';
  if (platform === 'linux' && arch === 'x64') return 'x86_64-unknown-linux-gnu';
  if (platform === 'linux' && arch === 'arm64') return 'aarch64-unknown-linux-gnu';
  return null;
}

function rustupUrl() {
  if (process.platform === 'win32' && process.arch === 'x64') {
    return 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe';
  }
  if (process.platform === 'win32' && process.arch === 'arm64') {
    return 'https://static.rust-lang.org/rustup/dist/aarch64-pc-windows-msvc/rustup-init.exe';
  }
  if (process.platform === 'darwin' && process.arch === 'arm64') {
    return 'https://static.rust-lang.org/rustup/dist/aarch64-apple-darwin/rustup-init';
  }
  if (process.platform === 'darwin' && process.arch === 'x64') {
    return 'https://static.rust-lang.org/rustup/dist/x86_64-apple-darwin/rustup-init';
  }
  if (process.platform === 'linux' && process.arch === 'arm64') {
    return 'https://static.rust-lang.org/rustup/dist/aarch64-unknown-linux-gnu/rustup-init';
  }
  return 'https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init';
}

function download(url, destination) {
  return new Promise((resolve, reject) => {
    const request = get(url, (response) => {
      if (response.statusCode >= 300 && response.statusCode < 400 && response.headers.location) {
        response.resume();
        download(new URL(response.headers.location, url).toString(), destination).then(
          resolve,
          reject,
        );
        return;
      }
      if (response.statusCode !== 200) {
        response.resume();
        reject(new Error(`HTTP ${response.statusCode}`));
        return;
      }
      const file = createWriteStream(destination);
      response.pipe(file);
      file.on('finish', () => file.close(resolve));
      file.on('error', reject);
    });
    request.on('error', reject);
  });
}

async function installRust() {
  if (SKIP_RUST) {
    log('Skipping Rust setup (--skip-rust).');
    return;
  }

  addCargoBinToPath();
  if (!hasCommand('rustup')) {
    const tempDir = path.join(os.tmpdir(), 'android-ui-mcp-server-setup');
    const installer = path.join(
      tempDir,
      process.platform === 'win32' ? 'rustup-init.exe' : 'rustup-init',
    );
    mkdirSync(tempDir, { recursive: true });
    log('rustup not found; downloading the official rustup installer.');
    await download(rustupUrl(), installer);
    if (process.platform !== 'win32') chmodSync(installer, 0o755);
    run(installer, ['-y']);
    rmSync(installer, { force: true });
    addCargoBinToPath();
  }

  if (!hasCommand('cargo') || !hasCommand('rustup')) {
    fail(
      'Rust installation completed, but cargo/rustup is not available. Restart the terminal and run Install: All again.',
    );
  }

  const target = rustupTarget();
  if (target) run('rustup', ['toolchain', 'install', 'stable', '--profile', 'minimal']);
  run('rustup', ['component', 'add', 'rustfmt', 'clippy']);
  if (target) run('rustup', ['target', 'add', target]);
  run('cargo', ['fetch', '--locked']);

  if (INSTALL_RUST_TOOLS) {
    run(process.platform === 'win32' ? 'npm.cmd' : 'npm', ['run', 'setup:rust-tools']);
  } else {
    log('Skipping Rust quality tools (--skip-rust-tools).');
  }
}

async function main() {
  if (process.versions.node.split('.')[0] < 20) {
    fail(`Node.js 20 or newer is required (found ${process.versions.node}).`);
  }
  if (!hasCommand('npm'))
    fail('npm was not found on PATH. Install Node.js 20+ and run this task again.');

  log(`Platform: ${process.platform} ${process.arch}`);
  run(process.platform === 'win32' ? 'npm.cmd' : 'npm', [
    'ci',
    '--include=dev',
    '--ignore-scripts',
  ]);

  const installerPackage = path.join(ROOT, 'installer', 'package-lock.json');
  if (existsSync(installerPackage)) {
    run(
      process.platform === 'win32' ? 'npm.cmd' : 'npm',
      ['ci', '--include=dev', '--ignore-scripts'],
      path.join(ROOT, 'installer'),
    );
  }

  await installRust();
  log('All JavaScript and Rust project dependencies are ready.');
  log('Run `npm run build:ui` or use the `Run: Tauri app (build + launch)` task.');
}

main().catch((error) => fail(error instanceof Error ? error.message : String(error)));
