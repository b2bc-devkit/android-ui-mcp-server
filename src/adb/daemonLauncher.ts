import { execa } from 'execa';

/** Result of an `adb start-server` invocation. */
interface AdbDaemonStartResult {
  success: boolean;
  exitCode?: number;
  output?: string;
}

/**
 * Abstraction over spawning the ADB daemon (`adb start-server`).
 * Allows tests to inject a mock launcher without spawning a real process.
 */
export interface AdbDaemonLauncher {
  /**
   * Starts the ADB daemon using the given executable.
   * @param adbExecutable - Path to or name of the `adb` binary.
   * @param env - Optional environment variables for the child process.
   * @returns The result of the `adb start-server` command.
   */
  startServer(adbExecutable: string, env?: NodeJS.ProcessEnv): Promise<AdbDaemonStartResult>;
}

/**
 * Default {@link AdbDaemonLauncher} implementation that shells out to the
 * `adb` binary via `execa`.
 */
class ExecaAdbDaemonLauncher implements AdbDaemonLauncher {
  async startServer(
    adbExecutable: string,
    env: NodeJS.ProcessEnv = process.env,
  ): Promise<AdbDaemonStartResult> {
    // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
    const result = await execa(adbExecutable, ['start-server'], {
      reject: false,
      all: true,
      env: { ...env },
    });

    const combinedOutput = String(result.all || result.stderr || result.stdout || '').trim();

    return {
      success: result.exitCode === 0,
      exitCode: result.exitCode,
      output: combinedOutput || undefined,
    };
  }
}

/**
 * Creates the default {@link AdbDaemonLauncher} backed by `execa`.
 * @returns A new launcher instance.
 */
export function createDefaultAdbDaemonLauncher(): AdbDaemonLauncher {
  return new ExecaAdbDaemonLauncher();
}
