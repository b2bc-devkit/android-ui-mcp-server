import { spawn } from 'node:child_process';
import fs from 'node:fs';
import { cleanStateFiles, pidFile } from './helpers.js';

function processRunning(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

function killProcess(pid: number): Promise<void> {
  return new Promise((resolve) => {
    // The app may already be gone (e.g. the shutdown spec exits it via
    // `request_app_shutdown`).
    if (!processRunning(pid)) {
      resolve();
      return;
    }
    // On Windows use taskkill; on Unix use kill.
    const cmd =
      process.platform === 'win32'
        ? spawn('taskkill', ['/PID', String(pid), '/F'], { stdio: 'ignore' })
        : spawn('kill', [String(pid)], { stdio: 'ignore' });
    cmd.on('error', () => resolve());
    cmd.on('exit', () => resolve());
  });
}

async function globalTeardown(): Promise<void> {
  if (fs.existsSync(pidFile)) {
    const pid = Number(fs.readFileSync(pidFile, 'utf8').trim());
    if (Number.isInteger(pid) && pid > 1) {
      await killProcess(pid);
    }
  }

  cleanStateFiles();
}

export default globalTeardown;
