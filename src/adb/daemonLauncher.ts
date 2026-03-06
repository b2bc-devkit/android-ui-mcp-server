import { execa } from 'execa';

export interface AdbDaemonStartResult {
  success: boolean;
  exitCode?: number;
  output?: string;
}

export interface AdbDaemonLauncher {
  startServer(adbExecutable: string, env?: NodeJS.ProcessEnv): Promise<AdbDaemonStartResult>;
}

export class ExecaAdbDaemonLauncher implements AdbDaemonLauncher {
  async startServer(adbExecutable: string, env: NodeJS.ProcessEnv = process.env): Promise<AdbDaemonStartResult> {
    const result = await execa(adbExecutable, ['start-server'], {
      reject: false,
      all: true,
      env: { ...env }
    });

    const combinedOutput = String(result.all || result.stderr || result.stdout || '').trim();

    return {
      success: result.exitCode === 0,
      exitCode: result.exitCode,
      output: combinedOutput || undefined
    };
  }
}

export function createDefaultAdbDaemonLauncher(): AdbDaemonLauncher {
  return new ExecaAdbDaemonLauncher();
}
