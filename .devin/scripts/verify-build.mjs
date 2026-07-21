#!/usr/bin/env node
/**
 * verify-build.mjs — Stop hook for Devin CLI.
 *
 * Runs a full verification build before the agent is allowed to finish.
 * Uses `npm run verify` which chains all gates via Wireit (Google's
 * incremental build tool):
 *
 *   Quality gates (Wireit-cached, skipped if inputs unchanged):
 *     - vite build (UI)
 *     - biome:check (TypeScript/JS lint)
 *     - trivy:scan (security scan)
 *     - cargo:fmt (Rust formatting)
 *     - cargo:clippy (Rust lints)
 *     - cargo:deny (dependency/license/security audit)
 *     - cargo:machete (unused dependencies)
 *
 *   Release builds (Wireit-cached):
 *     - build:rust (cargo build --release -p mcp-server)
 *     - build:tauri (cargo build --release -p android-ui-mcp-server-app)
 *     - build:installer (cargo build --release --manifest-path installer/src-tauri)
 *
 * If any step fails, the hook blocks the Stop event (exit code 2) with a
 * clear reason, forcing the agent to fix the issue before finishing.
 *
 * If all steps pass, the hook exits 0 (allow stop).
 */
import { execSync } from 'node:child_process';
import os from 'node:os';
import path from 'node:path';

const cargoBin = path.join(os.homedir(), '.cargo', 'bin');
if (!process.env.PATH.split(path.delimiter).includes(cargoBin)) {
  process.env.PATH = `${cargoBin}${path.delimiter}${process.env.PATH}`;
}

const projectDir = process.env.DEVIN_PROJECT_DIR || process.cwd();
const npmCmd = process.platform === 'win32' ? 'npm.cmd' : 'npm';

// Timeout is generous — release builds can take 4-5 minutes on slower
// machines, and the Stop hook has a 600s (10min) limit.
const TIMEOUT = 600000;

process.stderr.write(
  '\n[verify-build] Running: npm run verify (Wireit-cached full verification)\n',
);

try {
  execSync([npmCmd, 'run', 'verify'].join(' '), {
    cwd: projectDir,
    stdio: 'pipe',
    timeout: TIMEOUT,
    encoding: 'utf8',
  });
  process.stderr.write('[verify-build] OK: npm run verify\n');
} catch (err) {
  const stdout = err.stdout || '';
  const stderr = err.stderr || '';
  const source = stderr || stdout;
  const lastLines = source.split('\n').slice(-30).join('\n');
  const detail = lastLines || err.message || 'Unknown error';

  const response = {
    decision: 'block',
    reason: `Full build verification failed. Fix the following before finishing:\n\nBUILD FAILED: npm run verify\n${detail}`,
  };
  process.stdout.write(JSON.stringify(response));
  process.exit(2);
}

process.stderr.write('\n[verify-build] All build steps passed.\n');
process.exit(0);
