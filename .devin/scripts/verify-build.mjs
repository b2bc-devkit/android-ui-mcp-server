#!/usr/bin/env node
/**
 * verify-build.mjs — Stop hook for Devin CLI.
 *
 * Runs a fast verification before the agent is allowed to finish.
 * Default: `npm run verify:quick` which chains all gates via Wireit
 * (Google's incremental build tool):
 *
 *   Quality gates (Wireit-cached, skipped if inputs unchanged):
 *     - vite build (UI)
 *     - oxlint (TypeScript/JS lint)
 *     - trivy:scan (security scan)
 *     - cargo:fmt (Rust formatting)
 *     - cargo:clippy (Rust lints + full-workspace type check, all targets)
 *     - cargo:deny (dependency/license/security audit)
 *     - cargo:machete (unused dependencies)
 *     - vitest (unit + scripts tests)
 *     - check:installer (cargo check on the standalone installer workspace)
 *
 * The three release builds are skipped on purpose: `cargo clippy
 * --workspace --all-targets` already type-checks every crate, and
 * release codegen/LTO/linking adds minutes without catching additional
 * source errors. Set VERIFY_FULL=1 to run `npm run verify` instead,
 * which adds:
 *     - build:rust (cargo build --release -p mcp-server -p android-mcp-proxy)
 *     - build:tauri (cargo build --release -p android-ui-mcp-server-app)
 *     - build:installer (cargo build --release --manifest-path installer/src-tauri)
 *
 * The child's output is STREAMED to this hook's stderr (visible live in
 * the Devin UI) instead of being buffered — a `cargo build --release`
 * can run for minutes, and silence reads as a hang.
 *
 * On top of the raw output, the hook prints a progress line every time a
 * Wireit step changes state and a heartbeat every ~15 s of silence:
 *
 *   [verify] 9/16 steps (56%) — running: build:tauri — elapsed 84s
 *
 * The step list is computed from the `wireit` dependency graph in
 * package.json, so it stays correct when gates are added or removed.
 *
 * If any step fails, the hook blocks the Stop event (exit code 2) with a
 * clear reason, forcing the agent to fix the issue before finishing.
 * If all steps pass, the hook exits 0 (allow stop).
 */
import { spawn } from 'node:child_process';
import { readFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const cargoBin = path.join(os.homedir(), '.cargo', 'bin');
if (!process.env.PATH.split(path.delimiter).includes(cargoBin)) {
  process.env.PATH = `${cargoBin}${path.delimiter}${process.env.PATH}`;
}

const projectDir = process.env.DEVIN_PROJECT_DIR || process.cwd();
const HEARTBEAT_MS = 15_000;
const MAX_TAIL = 40;

// ── Wireit step list for `verify`/`verify:quick` (progress denominator) ─
// The `verify` / `verify:quick` scripts delegate to `verify:wireit` /
// `verify:quick:wireit`, whose `wireit` config entry declares the real
// dependency graph. Walking it recursively yields every step name
// Wireit can report as `[name]`.
function collectSteps(rootName) {
  let pkg;
  try {
    pkg = JSON.parse(readFileSync(path.join(projectDir, 'package.json'), 'utf8'));
  } catch {
    return [];
  }
  const wireit = pkg.wireit || {};
  const seen = new Set();
  const order = [];
  const visit = (name) => {
    if (seen.has(name)) return;
    seen.add(name);
    for (const dep of wireit[name]?.dependencies || []) {
      const depName = typeof dep === 'string' ? dep : dep?.script;
      if (typeof depName === 'string') visit(depName);
    }
    order.push(name);
  };
  visit(rootName);
  return order;
}

const full = process.env.VERIFY_FULL === '1';
const verifyCmd = full ? 'npm run verify' : 'npm run verify:quick';
const steps = collectSteps(full ? 'verify:wireit' : 'verify:quick:wireit');
const total = steps.length || 1;
const done = new Set();
const running = new Set();
const startedAt = Date.now();
const tail = [];

const elapsed = () => Math.round((Date.now() - startedAt) / 1000);
// oxlint-disable-next-line no-control-regex -- ANSI SGR stripping requires the ESC control char
const stripAnsi = (s) => s.replace(/\x1b\[[0-9;]*m/g, '');

function report(note = '') {
  const pct = Math.min(100, Math.round((done.size / total) * 100));
  const run = running.size ? ` — running: ${[...running].join(', ')}` : '';
  const tail_ = note ? ` — ${note}` : '';
  process.stderr.write(
    `[verify] ${done.size}/${total} steps (${pct}%)${run} — elapsed ${elapsed()}s${tail_}\n`,
  );
}

// ── Child output parsing ────────────────────────────────────────────────
// Wireit task lines look like `✅ [cargo:fmt] Already fresh` or
// `🏃 [build:tauri] Running command "…"`. The bracketed name is the step
// id; keywords in the line tell us the state transition.
const STEP_RE = /\[(?<name>[^\]]+)\]/;

function onLine(rawLine) {
  const line = stripAnsi(rawLine).replace(/\r$/, '');
  if (line.trim() === '') return;

  // Forward every line so the user sees real progress (cargo "Compiling …"
  // lines included).
  process.stderr.write(`${line}\n`);
  tail.push(line);
  if (tail.length > MAX_TAIL) tail.shift();

  const m = STEP_RE.exec(line);
  if (!m || !steps.includes(m.groups.name)) return;
  const name = m.groups.name;
  if (/Running command|Serving|Listening/i.test(line)) {
    running.add(name);
    done.delete(name);
  } else {
    // ✅/⏭/cached/"No command to execute" — and also ❌ failed: failures
    // end the run, so marking the step done is fine for the final report.
    done.add(name);
    running.delete(name);
  }
  report();
}

function wireLines(stream) {
  let buf = '';
  stream.setEncoding('utf8');
  stream.on('data', (chunk) => {
    buf += chunk;
    let idx;
    while ((idx = buf.indexOf('\n')) !== -1) {
      onLine(buf.slice(0, idx));
      buf = buf.slice(idx + 1);
    }
  });
  stream.on('end', () => {
    if (buf.trim() !== '') onLine(buf);
  });
}

// ── Run ─────────────────────────────────────────────────────────────────
process.stderr.write(
  `\n[verify-build] Running: ${verifyCmd} (Wireit-cached ${full ? 'full verification + release builds' : 'quick verification — VERIFY_FULL=1 for release builds'})\n`,
);
report();

const beat = setInterval(() => report('still running'), HEARTBEAT_MS);
beat.unref?.();

const child = spawn(verifyCmd, [], {
  cwd: projectDir,
  shell: true,
  stdio: ['ignore', 'pipe', 'pipe'],
});
wireLines(child.stdout);
wireLines(child.stderr);

let finished = false;
function finish(code, extra = '') {
  if (finished) return;
  finished = true;
  clearInterval(beat);

  if (code === 0) {
    report();
    process.stderr.write('\n[verify-build] All build steps passed.\n');
    process.exit(0);
  }

  const lastLines = tail.slice(-MAX_TAIL).join('\n');
  const detail = lastLines || extra || 'Unknown error';
  const response = {
    decision: 'block',
    reason: `Build verification failed. Fix the following before finishing:\n\nBUILD FAILED: ${verifyCmd}\n${detail}`,
  };
  process.stdout.write(JSON.stringify(response));
  process.exit(2);
}

child.on('error', (err) => finish(1, err.message));
child.on('exit', (code, signal) => finish(code ?? (signal ? 1 : 0)));
