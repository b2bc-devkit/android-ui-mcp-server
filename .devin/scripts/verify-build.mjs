#!/usr/bin/env node
/**
 * verify-build.mjs — Stop hook for Devin CLI.
 *
 * Verifies the change, produces a fresh binary and restarts the app —
 * fast, incremental, parallel. Three things run at once:
 *
 *   Track A: `npm run verify:quick` — all quality gates (readme-nav,
 *            build:ui, lint:check, trivy, cargo:deny, cargo:clippy,
 *            cargo:machete, cargo:fmt) + unit/script tests +
 *            check:installer. Fully Wireit-cached, so unchanged gates
 *            are skipped instantly. Deliberately NO release builds —
 *            a cold `--release` of three binaries can exceed the hook
 *            budget on its own.
 *   Track B: `cargo build` (debug) of the app + proxy — incremental
 *            and several times faster than release; produces
 *            target/debug/android-ui-mcp-server(.exe) for restart.
 *            The mcp-server lib builds transitively. Cargo serializes
 *            its own parts on the target-dir lock (a cached/skipped
 *            clippy doesn't even contend); all non-cargo gates run
 *            truly in parallel with the build.
 *
 * On success the hook kills the running app via the repo's
 * killRunningInstances.mjs and spawns the fresh debug binary detached,
 * so the session always ends with a live, up-to-date instance. The
 * extra kill also covers the "nothing changed" case where the
 * single-instance plugin would otherwise route the new launch to a
 * stale process.
 *
 * Progress: a line per Wireit step transition plus a heartbeat every
 * ~15 s of silence, e.g.
 *   [verify] 9/16 steps (56%) — running: build:ui — elapsed 84s
 *
 * Any failing track — or failure to start the new instance — blocks the
 * Stop event (exit 2) with the tail of the failed output, forcing the
 * agent to fix it before finishing.
 */
import { spawn, spawnSync } from 'node:child_process';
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

// ── Instance management ────────────────────────────────────────────────
// Reuses the repo's kill script (same one Wireit runs before binary
// builds): it terminates android-ui-mcp-server, android-mcp-proxy and the
// installer binary on every platform, and treats "nothing running" as
// fine. Output goes to stderr — stdout is reserved for the hook's JSON.
function killRunningInstance() {
  const res = spawnSync(process.execPath, ['scripts/killRunningInstances.mjs'], {
    cwd: projectDir,
    encoding: 'utf8',
    windowsHide: true,
  });
  const out = `${res.stdout ?? ''}${res.stderr ?? ''}`.trim();
  if (out) process.stderr.write(`${out}\n`);
  if (res.error || res.status !== 0) {
    process.stderr.write(
      `[verify-build] Kill script reported a problem (exit ${res.status}) — continuing anyway.\n`,
    );
  }
}

// Spawn the freshly built binary detached so it outlives this hook.
// A missing binary after a green build means something is off — block.
function startNewInstance() {
  if (!existsSync(exePath)) {
    process.stderr.write(`[verify-build] Built binary not found: ${exePath}\n`);
    return false;
  }
  process.stderr.write(`[verify-build] Starting new instance: ${exePath}\n`);
  try {
    const app = spawn(exePath, [], {
      cwd: projectDir,
      detached: true,
      stdio: 'ignore',
      windowsHide: true,
    });
    app.on('error', (err) => {
      process.stderr.write(`[verify-build] New instance failed to start: ${err.message}\n`);
    });
    app.unref();
    process.stderr.write(`[verify-build] New instance started (pid ${app.pid}).\n`);
    return true;
  } catch (err) {
    process.stderr.write(`[verify-build] Failed to start instance: ${err?.message ?? err}\n`);
    return false;
  }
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
    process.stderr.write(`[verify-build] Stopping running ${EXE_NAME} instance (if any)…\n`);
    killRunningInstance();
    if (startNewInstance()) {
      process.exit(0);
    }
    const response = {
      decision: 'block',
      reason: `Verification passed but the new app instance failed to start (${exePath}). Investigate before finishing.`,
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
