#!/usr/bin/env node
/**
 * Coverage gate — fails unless every in-scope Rust source file has exactly
 * 100% line coverage, measured with cargo-llvm-cov (LLVM source-based
 * coverage, LCOV output). Lines without executable `DA` records are not
 * counted: llvm-cov's LCOV `LF` totals can include skipped generic
 * instantiations that its own region report does not consider coverable.
 *
 * Usage:
 *   node scripts/check-coverage.mjs           # run llvm-cov for the workspace, then check
 *   node scripts/check-coverage.mjs <main.lcov> # check an existing LCOV report only
 *
 * Linux CI is the authoritative platform for this gate. A local macOS run is
 * useful for finding regressions, but platform-specific production branches
 * (especially Windows update code and OS integration glue) cannot all be
 * executed there; do not add macOS-only exceptions to mask those files.
 */

import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');

/**
 * Files allowed to have uncovered lines, with the maximum number of
 * uncovered lines tolerated. Everything else must be at exactly 100%.
 *
 * Only true entry-point glue belongs here — code that cannot be exercised
 * by `cargo test` because it requires the OS event loop / process entry.
 */
const ALLOWED_UNCOVERED = [
  {
    match: /src\/main\.rs$/,
    max: 30,
    reason: 'binary entry point (fn main) — not executable under cargo test',
  },
  {
    // Test-support doubles (fake ADB server etc.) are infrastructure for the
    // test suite itself, not shipped application code.
    match: /src\/testutil\//,
    max: Number.POSITIVE_INFINITY,
    reason: 'test-support utilities (cfg(test)/test-util only)',
  },
  {
    // e2e_bridge: the `accept()` error arm has no failure seam (serve owns the
    // listener), and the live-preview/inject-touch success tails need a real
    // scrcpy session — the 60-line fake-session rig in commands.rs' lp_rig is
    // not reachable from this module.
    match: /e2e_bridge\.rs$/,
    max: 13,
    reason: 'accept-err arm + live-session success tails — no test seam',
  },
];

function parseLcov(text) {
  /** @type {Map<string, {lines: Map<number, number>}>} */
  const files = new Map();
  let current = null;
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (line.startsWith('SF:')) {
      current = { lines: new Map() };
      files.set(line.slice(3), current);
    } else if (line.startsWith('DA:') && current) {
      const [lineNo, count] = line
        .slice(3)
        .split(',')
        .map((part) => Number.parseInt(part, 10) || 0);
      current.lines.set(lineNo, Math.max(current.lines.get(lineNo) || 0, count));
    } else if (line === 'end_of_record') {
      current = null;
    }
  }
  return files;
}

function runLcov(label, args, outputPath) {
  console.log(`\n=== ${label}: cargo llvm-cov ${args.join(' ')} ===`);
  execFileSync('cargo', ['llvm-cov', ...args, '--lcov', '--output-path', outputPath], {
    cwd: ROOT,
    stdio: 'inherit',
    shell: process.platform === 'win32',
  });
  return resolve(ROOT, outputPath);
}

function checkFile(path, counts) {
  const uncoveredLines = [...counts.lines.entries()]
    .filter(([, count]) => count === 0)
    .map(([line]) => line)
    .toSorted((a, b) => a - b);
  const uncovered = uncoveredLines.length;
  if (uncovered === 0) return null;
  // Only repository sources count — llvm-cov also reports instrumented
  // dependency sources (e.g. .cargo/registry), which are out of scope.
  const abs = resolve(path);
  if (!abs.startsWith(ROOT)) return { path, uncovered, allowed: true, dep: true, silent: true };
  const norm = abs.slice(ROOT.length).replace(/\\/g, '/').replace(/^\//, '');
  for (const rule of ALLOWED_UNCOVERED) {
    if (rule.match.test(norm) && uncovered <= rule.max) {
      return { path: norm, uncovered, uncoveredLines, allowed: true, reason: rule.reason };
    }
  }
  return { path: norm, uncovered, uncoveredLines, allowed: false };
}

function report(name, lcovPath) {
  const files = parseLcov(readFileSync(lcovPath, 'utf8'));
  const failures = [];
  const allowed = [];
  let totalLf = 0;
  let totalLh = 0;
  for (const [path, counts] of files) {
    // Skip files with no executable line records — e.g. pure re-export shims
    // and llvm-lcov skipped-instantiation artifacts.
    if (counts.lines.size === 0) continue;
    const verdict = checkFile(path, counts);
    if (verdict?.dep) continue; // out-of-repo dependency sources
    totalLf += counts.lines.size;
    totalLh += [...counts.lines.values()].filter((count) => count > 0).length;
    if (verdict) (verdict.allowed ? allowed : failures).push(verdict);
  }
  const pct = totalLf === 0 ? 100 : (totalLh / totalLf) * 100;
  console.log(`\n--- ${name}: ${(pct).toFixed(2)}% lines (${totalLh}/${totalLf}) ---`);
  for (const a of allowed) {
    console.log(`  allowed  ${a.uncovered} uncovered  ${a.path}  (${a.reason})`);
  }
  for (const f of failures.toSorted((a, b) => b.uncovered - a.uncovered)) {
    const shown = f.uncoveredLines.slice(0, 30).join(',');
    const more = f.uncoveredLines.length > 30 ? `, … +${f.uncoveredLines.length - 30} more` : '';
    console.log(`  FAIL     ${f.uncovered} uncovered  ${f.path}  lines ${shown}${more}`);
  }
  return failures;
}

const args = process.argv.slice(2);
const positional = args.filter((a) => !a.startsWith('--'));

const failures = [];

if (positional.length > 0) {
  const mainLcov = positional[0];
  failures.push(...report('main workspace', resolve(ROOT, mainLcov)));
} else {
  const mainLcov = runLcov(
    'main workspace',
    ['--workspace', '--locked'],
    'target/llvm-cov-main.lcov',
  );
  failures.push(...report('main workspace', mainLcov));
}

if (failures.length > 0) {
  console.error(
    `\nCoverage gate FAILED: ${failures.length} file(s) below 100% line coverage.`,
  );
  process.exit(1);
}
console.log('\nCoverage gate PASSED: 100% line coverage on all in-scope files.');
