#!/usr/bin/env node
/**
 * verify-build.mjs — Stop hook for Devin CLI.
 *
 * Verifies the change and produces a fresh binary — fast, incremental,
 * parallel. It deliberately does NOT start the app afterwards: the
 * Homebrew-installed app is the runtime instance, and starting a second
 * workspace-built server here would conflict with it. Two things run at once:
 *
 *   Track A: `npm run verify:quick` — all quality gates (readme-nav,
 *            build:ui, lint:check, trivy, cargo:deny, cargo:clippy,
 *            cargo:machete, cargo:fmt) + unit/script tests. Fully
 *            Wireit-cached, so unchanged gates are skipped instantly.
 *            Deliberately NO release builds — a cold `--release` can
 *            exceed the hook budget on its own.
 *   Track B: `cargo build` (debug) of the app + proxy — incremental
 *            and several times faster than release; proves that
 *            target/debug/android-ui-mcp-server(.exe) can be produced.
 *            The mcp-server lib builds transitively. Cargo serializes
 *            its own parts on the target-dir lock (a cached/skipped
 *            clippy doesn't even contend); all non-cargo gates run
 *            truly in parallel with the build.
 *
 * On success the hook only verifies that the expected debug binary
 * exists. It neither kills nor starts app instances: process lifecycle is
 * owned by the user/Homebrew installation, not by this verification hook.
 *
 * Progress: a line per Wireit step transition plus a heartbeat every
 * ~15 s of silence, e.g.
 *   [verify] 9/16 steps (56%) — running: build:ui — elapsed 84s
 *
 * Any failing track — or a missing expected binary after a green build —
 * blocks the Stop event (exit 2) with the tail of the failed output,
 * forcing the agent to fix it before finishing.
 */
import { spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const cargoBin = path.join(os.homedir(), '.cargo', 'bin');
if (!process.env.PATH.split(path.delimiter).includes(cargoBin)) {
  process.env.PATH = `${cargoBin}${path.delimiter}${process.env.PATH}`;
}

const projectDir = process.env.DEVIN_PROJECT_DIR || process.cwd();
const HEARTBEAT_MS = 15_000;
const MAX_TAIL = 40;
const PROFILE = 'debug';
const EXE_NAME =
  process.platform === 'win32' ? 'android-ui-mcp-server.exe' : 'android-ui-mcp-server';
const exePath = path.join(projectDir, 'target', PROFILE, EXE_NAME);

// ── Wireit step list (progress denominator for track A) ────────────────
// Walking the `verify:quick:wireit` dependency graph in package.json
// yields every step name Wireit can report as `[name]`.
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

const startedAt = Date.now();
const elapsed = () => Math.round((Date.now() - startedAt) / 1000);
// oxlint-disable-next-line no-control-regex -- ANSI SGR stripping requires the ESC control char
const stripAnsi = (s) => s.replace(/\x1b\[[0-9;]*m/g, '');

// ── Tracks ──────────────────────────────────────────────────────────────
const tracks = [
  {
    label: 'verify',
    cmd: 'npm run verify:quick',
    steps: collectSteps('verify:quick:wireit'),
    done: new Set(),
    running: new Set(),
    tail: [],
  },
  {
    label: 'cargo',
    cmd: 'cargo build -p android-ui-mcp-server-app -p android-mcp-proxy',
    steps: null,
    crates: 0,
    tail: [],
  },
];

function report(track, note = '') {
  const tail_ = note ? ` — ${note}` : '';
  if (track.steps) {
    const total = track.steps.length || 1;
    const pct = Math.min(100, Math.round((track.done.size / total) * 100));
    const run = track.running.size ? ` — running: ${[...track.running].join(', ')}` : '';
    process.stderr.write(
      `[${track.label}] ${track.done.size}/${total} steps (${pct}%)${run} — elapsed ${elapsed()}s${tail_}\n`,
    );
  } else {
    process.stderr.write(`[${track.label}] ${track.crates} crates — elapsed ${elapsed()}s${tail_}\n`);
  }
}

// Wireit task lines: `✅ [build:ui] Already fresh`, `🏃 [x] Running command…`.
const STEP_RE = /\[(?<name>[^\]]+)\]/;

function onLine(track, rawLine) {
  const line = stripAnsi(rawLine).replace(/\r$/, '');
  if (line.trim() === '') return;

  process.stderr.write(`${line}\n`);
  track.tail.push(line);
  if (track.tail.length > MAX_TAIL) track.tail.shift();

  if (track.steps) {
    const m = STEP_RE.exec(line);
    if (!m || !track.steps.includes(m.groups.name)) return;
    const name = m.groups.name;
    if (/Running command|Serving|Listening/i.test(line)) {
      track.running.add(name);
      track.done.delete(name);
    } else {
      // ✅/⏭/cached/"No command to execute" — and ❌ failed too: the run
      // ends, so counting it done is fine for the final report.
      track.done.add(name);
      track.running.delete(name);
    }
    report(track);
  } else if (/(^|\s)(Compiling|Finished|Blocking waiting)/.test(line)) {
    if (line.startsWith('Compiling')) track.crates += 1;
    report(track, line.trim().slice(0, 100));
  }
}

function wireLines(track, stream) {
  let buf = '';
  stream.setEncoding('utf8');
  stream.on('data', (chunk) => {
    buf += chunk;
    let idx;
    while ((idx = buf.indexOf('\n')) !== -1) {
      onLine(track, buf.slice(0, idx));
      buf = buf.slice(idx + 1);
    }
  });
  stream.on('end', () => {
    if (buf.trim() !== '') onLine(track, buf);
  });
}

// ── Built-artifact validation ─────────────────────────────────────────
// A missing binary after a green build means something is off — block.
function builtBinaryExists() {
  if (existsSync(exePath)) return true;
  process.stderr.write(`[verify-build] Built binary not found: ${exePath}\n`);
  return false;
}

// ── Run ─────────────────────────────────────────────────────────────────
process.stderr.write(
  `\n[verify-build] Running in parallel:\n` +
    `  A) ${tracks[0].cmd}  (all gates + tests)\n` +
    `  B) ${tracks[1].cmd}  (${PROFILE} binary)\n`,
);
for (const t of tracks) report(t);

const beat = setInterval(() => {
  for (const t of tracks) report(t, 'still running');
}, HEARTBEAT_MS);
beat.unref?.();

const pending = new Set();
let finished = false;

function finish(code) {
  if (finished) return;
  finished = true;
  clearInterval(beat);

  if (code === 0) {
    process.stderr.write('\n[verify-build] All checks passed and the binary built.\n');
    process.stderr.write('[verify-build] Not starting a workspace server; the Homebrew app owns runtime.\n');
    if (builtBinaryExists()) {
      process.exit(0);
    }
    const response = {
      decision: 'block',
      reason: `Verification passed but the expected binary is missing (${exePath}). Investigate before finishing.`,
    };
    process.stdout.write(JSON.stringify(response));
    process.exit(2);
  }

  const failed = tracks.filter((t) => t.code && t.code !== 0);
  const detail = failed
    .map((t) => `FAILED [${t.label}]: ${t.cmd}\n${t.tail.slice(-MAX_TAIL).join('\n')}`)
    .join('\n\n');
  const response = {
    decision: 'block',
    reason: `Build verification failed. Fix the following before finishing:\n\n${detail || 'Unknown error'}`,
  };
  process.stdout.write(JSON.stringify(response));
  process.exit(2);
}

function maybeFinish() {
  if (pending.size === 0) finish(tracks.every((t) => t.code === 0) ? 0 : 1);
}

for (const track of tracks) {
  pending.add(track);
  const child = spawn(track.cmd, [], {
    cwd: projectDir,
    shell: true,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  wireLines(track, child.stdout);
  wireLines(track, child.stderr);
  child.on('error', (err) => {
    track.tail.push(`spawn error: ${err.message}`);
    track.code = 1;
    pending.delete(track);
    maybeFinish();
  });
  child.on('exit', (code, signal) => {
    track.code = code ?? (signal ? 1 : 0);
    pending.delete(track);
    if (track.code === 0) {
      report(track, 'done');
    }
    maybeFinish();
  });
}
