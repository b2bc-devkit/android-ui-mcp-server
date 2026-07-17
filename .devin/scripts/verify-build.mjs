#!/usr/bin/env node
/**
 * verify-build.mjs — Stop hook for Devin CLI.
 *
 * Runs a full verification build before the agent is allowed to finish:
 *   1. npm run build          — UI (vite) + biome:check + trivy:scan
 *   2. npm run build:rust     — Rust MCP server backend (release)
 *   3. npm run build:tauri    — Tauri desktop app (release)
 *   4. cargo build --release  — Tauri installer (release, from installer/src-tauri)
 *
 * If any step fails, the hook blocks the Stop event (exit code 2) with a
 * clear reason, forcing the agent to fix the issue before finishing.
 *
 * If all steps pass, the hook exits 0 (allow stop).
 */
import { execSync } from 'node:child_process';
import { join } from 'node:path';

const projectDir = process.env.DEVIN_PROJECT_DIR || process.cwd();
const npmCmd = process.platform === 'win32' ? 'npm.cmd' : 'npm';
const cargoCmd = process.platform === 'win32' ? 'cargo.exe' : 'cargo';

// Timeout values are generous — release builds can take 4-5 minutes on
// slower machines, and the Stop hook has a 600s (10min) limit.
const steps = [
  {
    name: 'UI + lint + security (npm run build)',
    command: [npmCmd, 'run', 'build'],
    cwd: projectDir,
    timeout: 180000,
  },
  {
    name: 'Rust MCP server backend (npm run build:rust)',
    command: [npmCmd, 'run', 'build:rust'],
    cwd: projectDir,
    timeout: 420000,
  },
  {
    name: 'Tauri desktop app (npm run build:tauri)',
    command: [npmCmd, 'run', 'build:tauri'],
    cwd: projectDir,
    timeout: 420000,
  },
  {
    name: 'Tauri installer (cargo build --release in installer/src-tauri)',
    command: [cargoCmd, 'build', '--release'],
    cwd: join(projectDir, 'installer', 'src-tauri'),
    timeout: 420000,
  },
];

const failures = [];

for (const step of steps) {
  process.stderr.write(`\n[verify-build] Running: ${step.name}\n`);
  try {
    execSync(step.command.join(' '), {
      cwd: step.cwd,
      stdio: 'pipe',
      timeout: step.timeout,
      encoding: 'utf8',
    });
    process.stderr.write(`[verify-build] OK: ${step.name}\n`);
  } catch (err) {
    const stdout = err.stdout || '';
    const stderr = err.stderr || '';
    // Show last 20 lines of stderr (or stdout if stderr is empty)
    const source = stderr || stdout;
    const lastLines = source.split('\n').slice(-20).join('\n');
    const detail = lastLines || err.message || 'Unknown error';
    failures.push({ name: step.name, detail });
    process.stderr.write(`[verify-build] FAILED: ${step.name}\n`);
    process.stderr.write(`[verify-build] Last output:\n${detail}\n`);
  }
}

if (failures.length > 0) {
  const reason = failures.map((f) => `BUILD FAILED: ${f.name}\n${f.detail}`).join('\n\n');
  const response = {
    decision: 'block',
    reason: `Full build verification failed. Fix the following before finishing:\n\n${reason}`,
  };
  process.stdout.write(JSON.stringify(response));
  process.exit(2);
}

process.stderr.write('\n[verify-build] All build steps passed.\n');
process.exit(0);
