/**
 * Cross-platform bootstrap for all Rust quality, profiling and analysis tools
 * used by this repository.
 *
 * Installs (idempotent — skips anything already at the requested version):
 *   - cargo-deny      — dependency / license / security audit
 *   - cargo-machete   — unused dependency detection
 *   - cargo-dylint    — custom lint runner
 *   - dylint-link     — linker shim required by cargo-dylint
 *   - cargo-nextest   — process-per-test runner (~6x faster than cargo test)
 *   - cargo-flamegraph — CPU profiling (flamegraph generation)
 *   - samply          — CPU profiling (sampling profiler)
 *   - tauri-cli       — `cargo tauri build` for macOS .app/.dmg bundles
 *   - on macOS: Rust targets `aarch64-apple-darwin` + `x86_64-apple-darwin`
 *     (required for `--target universal-apple-darwin` builds)
 *   - nightly Rust toolchain `nightly-2026-10-15` with `rustc-dev`,
 *     `llvm-tools-preview` (required by dylint)
 *   - latest nightly Rust toolchain with `miri`, `rust-src` (required by
 *     `cargo miri`)
 *
 * Uses `cargo-binstall` for fast prebuilt-binary installation when available,
 * falling back to `cargo install --locked` from source otherwise.
 * `cargo-binstall` itself is installed automatically if missing.
 *
 * Usage:
 *   node scripts/setupRustTools.mjs              # install everything
 *   node scripts/setupRustTools.mjs --no-nightly # skip nightly toolchains
 *   node scripts/setupRustTools.mjs --no-miri    # skip miri toolchain
 *   node scripts/setupRustTools.mjs --no-dylint  # skip dylint toolchain
 *   node scripts/setupRustTools.mjs --force      # reinstall even if present
 *
 * Exits with code 0 on success, non-zero on any failure.
 */

import { execFileSync, spawnSync } from 'node:child_process';
import { homedir } from 'node:os';
import { join, resolve, sep } from 'node:path';
import process from 'node:process';

const FORCE = process.argv.includes('--force');
const SKIP_NIGHTLY = process.argv.includes('--no-nightly');
const SKIP_MIRI = process.argv.includes('--no-miri') || SKIP_NIGHTLY;
const SKIP_DYLINT_TC = process.argv.includes('--no-dylint') || SKIP_NIGHTLY;

// Pinned versions for reproducibility. Bump deliberately.
const BINSTALL_VERSION = '1.30.0';
const TOOLS = [
  { name: 'cargo-deny', version: '0.22.3' },
  { name: 'cargo-machete', version: '0.10.1' },
  { name: 'cargo-dylint', version: '6.6.0' },
  { name: 'dylint-link', version: '6.6.0' },
  { name: 'cargo-nextest', version: '0.9.154' },
  { name: 'samply', version: '0.13.1' },
  // Crate `tauri-cli` provides the `cargo-tauri` binary (`cargo tauri ...`).
  { name: 'tauri-cli', bin: 'cargo-tauri', version: '2.12.6' },
];
// cargo-flamegraph has no binstall package; built from source.
const FLAMEGRAPH_VERSION = '0.6.15';

const DYLINT_TOOLCHAIN = 'nightly-2026-10-15';
const DYLINT_COMPONENTS = ['rustc-dev', 'llvm-tools-preview'];
const MIRI_COMPONENTS = ['miri', 'rust-src'];

function log(msg) {
  console.log(`[setup:rust-tools] ${msg}`);
}

function warn(msg) {
  console.warn(`[setup:rust-tools] WARN: ${msg}`);
}

function fail(msg) {
  console.error(`[setup:rust-tools] ERROR: ${msg}`);
  process.exit(1);
}

/** Run a command, inheriting stdio. Throws on non-zero exit. */
function run(cmd, args, opts = {}) {
  const result = spawnSync(cmd, args, { stdio: 'inherit', shell: false, ...opts });
  if (result.status !== 0) {
    throw new Error(`\`${cmd} ${(args || []).join(' ')}\` exited with code ${result.status}`);
  }
  return result;
}

/** Check whether a binary is on PATH. */
function hasBinary(name) {
  try {
    execFileSync(process.platform === 'win32' ? 'where' : 'which', [name], { stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
}

/** Warn when `cargo` on PATH bypasses the rustup shim — rustup target and
 *  toolchain selection (`cargo +nightly`, cross-compile std such as
 *  x86_64-apple-darwin) silently won't apply. */
function checkCargoShim() {
  const which = process.platform === 'win32' ? 'where' : 'which';
  let cargoPath;
  try {
    cargoPath = execFileSync(which, ['cargo'], { encoding: 'utf8' }).split('\n')[0].trim();
  } catch {
    return; // a missing cargo is already a hard failure in main()
  }
  const cargoHome = process.env.CARGO_HOME ?? join(homedir(), '.cargo');
  const shimDir = resolve(join(cargoHome, 'bin')) + sep;
  if (!resolve(cargoPath).startsWith(shimDir)) {
    warn(
      `\`cargo\` resolves to ${cargoPath}, not the rustup shim in ${shimDir}. ` +
        'rustup targets/toolchains will not apply — put the rustup bin dir first in PATH.'
    );
  }
}

/** Detect whether cargo-binstall is available; install it if missing. */
function ensureBinstall() {
  if (hasBinary('cargo-binstall')) {
    log('cargo-binstall already on PATH');
    return;
  }
  log(`cargo-binstall not found; installing ${BINSTALL_VERSION} via cargo install`);
  try {
    run('cargo', ['install', '--version', BINSTALL_VERSION, '--locked', 'cargo-binstall']);
  } catch (e) {
    fail(`Failed to install cargo-binstall: ${e.message}`);
  }
}

/** Install a single tool via cargo-binstall (preferred) or cargo install. */
function installTool({ name, version, bin }) {
  const binary = bin ?? name;
  const label = `${name}@${version}`;
  if (!FORCE && hasBinary(binary)) {
    log(`${label} already installed (use --force to reinstall)`);
    return;
  }
  log(`Installing ${label} via cargo-binstall`);
  try {
    const binstallArgs = ['binstall', '-y', '--no-track', '--version', version, name];
    if (FORCE) binstallArgs.splice(1, 0, '--force');
    run('cargo', binstallArgs);
  } catch (e) {
    warn(`cargo-binstall failed for ${label}: ${e.message}; falling back to cargo install`);
    try {
      run('cargo', [
        'install',
        ...(FORCE ? ['--force'] : []),
        '--version',
        version,
        '--locked',
        name,
      ]);
    } catch (e2) {
      fail(`Failed to install ${label}: ${e2.message}`);
    }
  }
}

/** Install cargo-flamegraph from source (no binstall package available). */
function installFlamegraph() {
  const label = `cargo-flamegraph@${FLAMEGRAPH_VERSION}`;
  if (!FORCE && hasBinary('cargo-flamegraph')) {
    log(`${label} already installed (use --force to reinstall)`);
    return;
  }
  log(`Installing ${label} via cargo install (from source)`);
  try {
    run('cargo', ['install', '--version', FLAMEGRAPH_VERSION, '--locked', 'flamegraph']);
  } catch (e) {
    fail(`Failed to install ${label}: ${e.message}`);
  }
}

/** Ensure the Rust targets needed for `universal-apple-darwin` builds. */
function ensureMacosTargets() {
  if (process.platform !== 'darwin') return;
  for (const target of ['aarch64-apple-darwin', 'x86_64-apple-darwin']) {
    log(`Ensuring Rust target ${target}`);
    try {
      // `rustup target add` is idempotent — a no-op when already installed.
      run('rustup', ['target', 'add', target]);
    } catch (e) {
      fail(`Failed to add Rust target ${target}: ${e.message}`);
    }
  }
}

/** Install a Rust toolchain with components, idempotently. */
function installToolchain(toolchain, components) {
  log(`Ensuring toolchain ${toolchain} with components: ${components.join(', ')}`);
  // `rustup toolchain install` is idempotent: if the toolchain is already
  // present it just adds missing components. Each component needs its own
  // `--component` flag.
  const componentArgs = components.flatMap((c) => ['--component', c]);
  try {
    run('rustup', ['toolchain', 'install', toolchain, ...componentArgs]);
  } catch (e) {
    fail(`Failed to install toolchain ${toolchain}: ${e.message}`);
  }
}

function main() {
  log(`Platform: ${process.platform} ${process.arch}`);
  if (FORCE) log('Running with --force — reinstalling all tools');

  if (!hasBinary('cargo')) {
    fail('cargo not found on PATH. Install Rust via https://rustup.rs first.');
  }
  if (!hasBinary('rustup')) {
    fail('rustup not found on PATH. Install via https://rustup.rs first.');
  }
  checkCargoShim();

  ensureBinstall();

  for (const tool of TOOLS) installTool(tool);
  installFlamegraph();

  if (!SKIP_DYLINT_TC) {
    installToolchain(DYLINT_TOOLCHAIN, DYLINT_COMPONENTS);
  } else {
    log('Skipping dylint nightly toolchain (--no-dylint / --no-nightly)');
  }

  if (!SKIP_MIRI) {
    installToolchain('nightly', MIRI_COMPONENTS);
  } else {
    log('Skipping miri nightly toolchain (--no-miri / --no-nightly)');
  }

  ensureMacosTargets();

  log('All Rust quality, profiling and analysis tools are ready.');
  log('Available npm scripts:');
  log('  npm run cargo:deny         # dependency / license / security audit');
  log('  npm run cargo:machete      # unused dependency detection');
  log('  npm run cargo:clippy       # static anti-patterns / quality');
  log('  npm run cargo:fmt          # formatting check');
  log('  npm run cargo:dylint       # company custom lints (nightly)');
  log('  npm run cargo:miri         # memory-safety / UB detection (nightly)');
  log('  npm run bench              # criterion CPU benchmarks');
  log('  npm run bench:callgrind    # gungraun (Callgrind) instruction-count benchmarks');
  log('  npm run profile:flamegraph # CPU flamegraph');
  log('  npm run profile:samply     # CPU sampling profiler');
  log('  npm run profile:dhat       # heap profiling');
}

main();
