import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import {
  baseUrlFile,
  cleanStateFiles,
  deletePortFiles,
  mcpPortFile,
  pidFile,
  waitForPortFile,
} from './helpers.js';

function findBinary(): string {
  const candidates = [
    path.resolve('target', 'release', 'android-mcp-server.exe'),
    path.resolve('target', 'debug', 'android-mcp-server.exe'),
  ];
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) {
      return candidate;
    }
  }
  throw new Error('android-mcp-server binary not found. Build it with `npm run build:rust` first.');
}

async function globalSetup(): Promise<void> {
  cleanStateFiles();
  deletePortFiles();

  const binary = findBinary();
  const serverProcess = spawn(binary, [], {
    env: {
      ...process.env,
      ANDROID_MCP_FORCE_STANDALONE: '1',
      ANDROID_MCP_HTTP_PORT: '0',
      ANDROID_MCP_DAEMON_IDLE_TIMEOUT_SECS: '0',
      RUST_LOG: 'warn',
    },
    stdio: 'pipe',
  });

  // Keep stdin open so the daemon's stdio loop does not exit.
  serverProcess.stdin?.setDefaultEncoding('utf8');

  const [httpPort, mcpPort] = await Promise.all([
    waitForPortFile('android-ui-mcp-server.dashboard-port'),
    waitForPortFile('android-ui-mcp-server.mcp-port'),
  ]);

  fs.writeFileSync(baseUrlFile, `http://127.0.0.1:${httpPort}`);
  fs.writeFileSync(mcpPortFile, String(mcpPort));
  fs.writeFileSync(pidFile, String(serverProcess.pid));
}

export default globalSetup;
