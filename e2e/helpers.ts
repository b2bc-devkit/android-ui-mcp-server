import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

/// Discovery file published by the Tauri host (`android-mcp-host.json`) —
/// contains `{ protocolVersion, pid, port, instanceId, token }`.
const DISCOVERY_FILE_NAME = 'android-mcp-host.json';

export const discoveryFile = path.resolve('e2e', '.discovery.json');
export const pidFile = path.resolve('e2e', '.server-pid');

/// Per-user app-data directory where the Tauri host writes the discovery
/// file. Must match `discovery_dir()` in `crates/mcp-server/src/daemon.rs`.
function discoveryDir(): string {
  if (process.platform === 'win32') {
    return path.join(process.env.LOCALAPPDATA ?? '', 'AndroidMCPServer');
  }
  if (process.platform === 'darwin') {
    return path.join(process.env.HOME ?? '', 'Library', 'Application Support', 'AndroidMCPServer');
  }
  return path.join(
    process.env.XDG_CONFIG_HOME ?? path.join(process.env.HOME ?? '', '.config'),
    'android-mcp-server',
  );
}

export function discoveryFilePath(): string {
  return path.join(discoveryDir(), DISCOVERY_FILE_NAME);
}

export interface HostDiscovery {
  protocolVersion: number;
  pid: number;
  port: number;
  instanceId: string;
  token: string;
}

function readDiscoverySync(): HostDiscovery | null {
  const file = discoveryFilePath();
  if (!fs.existsSync(file)) return null;
  try {
    const content = fs.readFileSync(file, 'utf8').trim();
    return JSON.parse(content) as HostDiscovery;
  } catch {
    return null;
  }
}

export function waitForDiscovery(timeoutMs = 30_000): Promise<HostDiscovery> {
  const start = Date.now();
  return new Promise((resolve, reject) => {
    const tick = () => {
      const discovery = readDiscoverySync();
      if (discovery) {
        // Cache to e2e/.discovery.json for teardown.
        fs.writeFileSync(discoveryFile, JSON.stringify(discovery));
        resolve(discovery);
        return;
      }
      if (Date.now() - start > timeoutMs) {
        reject(
          new Error(`Discovery file ${discoveryFilePath()} was not written within ${timeoutMs}ms`),
        );
        return;
      }
      setTimeout(tick, 100);
    };
    tick();
  });
}

export function deleteDiscoveryFile(): void {
  const file = discoveryFilePath();
  if (fs.existsSync(file)) {
    fs.unlinkSync(file);
  }
}

export function getDiscovery(): HostDiscovery {
  if (fs.existsSync(discoveryFile)) {
    return JSON.parse(fs.readFileSync(discoveryFile, 'utf8')) as HostDiscovery;
  }
  throw new Error('Discovery file not found — global setup did not run.');
}

export function cleanStateFiles(): void {
  for (const file of [discoveryFile, pidFile]) {
    if (fs.existsSync(file)) {
      fs.unlinkSync(file);
    }
  }
}
