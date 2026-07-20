import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const DASHBOARD_PORT_FILE_NAME = 'android-ui-mcp-server.dashboard-port';
const MCP_PORT_FILE_NAME = 'android-ui-mcp-server.mcp-port';

export const baseUrlFile = path.resolve('e2e', '.base-url');
export const mcpPortFile = path.resolve('e2e', '.mcp-port');
export const pidFile = path.resolve('e2e', '.server-pid');

function tempFile(name: string): string {
  return path.join(os.tmpdir(), name);
}

function readPortFileSync(name: string): number | null {
  const file = tempFile(name);
  if (!fs.existsSync(file)) {
    return null;
  }
  const content = fs.readFileSync(file, 'utf8').trim();
  const port = Number(content);
  if (Number.isInteger(port) && port > 0 && port < 65536) {
    return port;
  }
  return null;
}

export function waitForPortFile(name: string, timeoutMs = 15_000): Promise<number> {
  const start = Date.now();
  return new Promise((resolve, reject) => {
    const tick = () => {
      const port = readPortFileSync(name);
      if (port !== null) {
        resolve(port);
        return;
      }
      if (Date.now() - start > timeoutMs) {
        reject(new Error(`Port file ${name} was not written within ${timeoutMs}ms`));
        return;
      }
      setTimeout(tick, 100);
    };
    tick();
  });
}

export function deletePortFiles(): void {
  for (const name of [DASHBOARD_PORT_FILE_NAME, MCP_PORT_FILE_NAME]) {
    const file = tempFile(name);
    if (fs.existsSync(file)) {
      fs.unlinkSync(file);
    }
  }
}

export function getBaseUrl(): string {
  return fs.readFileSync(baseUrlFile, 'utf8').trim();
}

export function getMcpPort(): number {
  return Number(fs.readFileSync(mcpPortFile, 'utf8').trim());
}

export function cleanStateFiles(): void {
  for (const file of [baseUrlFile, mcpPortFile, pidFile]) {
    if (fs.existsSync(file)) {
      fs.unlinkSync(file);
    }
  }
}
