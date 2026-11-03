import { execFileSync } from 'node:child_process';
import process from 'node:process';

/**
 * killRunningInstances — terminate running instances of the binaries this
 * workspace produces so release builds can overwrite them.
 *
 * Windows locks a running executable's image file: `cargo build --release`
 * (and the installer packaging step that rewrites the exe) then fails with
 * "Access denied (os error 5)" whenever the tray app or a spawned MCP proxy
 * is still up. The Devin `verify-build` stop hook can run `npm run verify`
 * at the end of agent sessions (VERIFY_FULL=1) — exactly when a test
 * instance is most likely to be alive — so this step runs as a Wireit
 * dependency of every build step that produces a binary. A missing
 * process is not an error.
 */

/** Binaries under target/release (and the installer target dir). */
const BINARIES = [
  'android-ui-mcp-server',
  'android-mcp-proxy',
  'android-ui-mcp-installer',
];

const isWindows = process.platform === 'win32';

for (const name of BINARIES) {
  const image = isWindows ? `${name}.exe` : name;
  try {
    // stderr is ignored — taskkill reports "process not found" on it and we
    // already print our own "none running" line for that case.
    const output = isWindows
      ? execFileSync('taskkill', ['/IM', image, '/F'], {
          encoding: 'utf8',
          stdio: ['ignore', 'pipe', 'ignore'],
        })
      : // Anchored on end-or-whitespace so `android-ui-mcp-server` does not
        // match `android-ui-mcp-server-app` in another process's cmdline.
        execFileSync('pkill', ['-f', `${name}([[:space:]]|$)`], {
          encoding: 'utf8',
          stdio: ['ignore', 'pipe', 'ignore'],
        });
    const detail = output.trim();
    console.log(`[kill:instances] ${image}: terminated${detail ? ` (${detail})` : ''}`);
  } catch {
    // taskkill exits 128 and pkill exits 1 when nothing matches — expected;
    // the point is only that nothing is left holding the file lock.
    console.log(`[kill:instances] ${image}: none running`);
  }
}
