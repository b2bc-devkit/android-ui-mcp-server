import { spawn } from 'node:child_process';
import fs from 'node:fs';
import { cleanStateFiles, pidFile } from './helpers.js';

function killProcess(pid: number): Promise<void> {
  return new Promise((resolve) => {
    const taskkill = spawn('taskkill', ['/PID', String(pid), '/F'], {
      stdio: 'ignore',
    });
    taskkill.on('error', () => resolve());
    taskkill.on('exit', () => resolve());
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
