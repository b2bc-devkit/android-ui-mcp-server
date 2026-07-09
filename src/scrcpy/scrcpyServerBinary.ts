/**
 * Scrcpy server binary provisioning.
 *
 * The scrcpy server (a `.jar` executed on-device via `app_process`) is not
 * bundled with this project. It is downloaded, once, directly from the
 * official Genymobile/scrcpy GitHub release assets, and cached under
 * `~/.android-mcp-server/` (the same directory used for the downloaded ADB
 * platform-tools) so subsequent Live Preview sessions start instantly.
 *
 * We deliberately implement this download ourselves (a single small binary
 * `fetch`) instead of depending on `@yume-chan/fetch-scrcpy-server`, which
 * pulls in an archive-extraction dependency chain with known critical
 * vulnerabilities (zip-slip in `@xhmikosr/decompress`) unrelated to our use
 * case — we only need the raw, unarchived server jar.
 */

import { createWriteStream, existsSync, mkdirSync } from 'node:fs';
import { promises as fs } from 'node:fs';
import { join } from 'node:path';
import { homedir } from 'node:os';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';

/** Version of the scrcpy server jar this project is compatible with (matches `ScrcpyOptions3_1`). */
export const SCRCPY_SERVER_VERSION = '3.1';

/** Root directory for downloaded runtime assets: `~/.android-mcp-server/` */
const DATA_DIR = join(homedir(), '.android-mcp-server');

/** Absolute path to the cached scrcpy-server jar. */
function getServerJarPath(): string {
  return join(DATA_DIR, `scrcpy-server-v${SCRCPY_SERVER_VERSION}.jar`);
}

/** Official GitHub release asset URL for the scrcpy server jar. */
function getServerJarDownloadUrl(): string {
  return `https://github.com/Genymobile/scrcpy/releases/download/v${SCRCPY_SERVER_VERSION}/scrcpy-server-v${SCRCPY_SERVER_VERSION}`;
}

/**
 * Ensures the scrcpy server jar is downloaded and cached locally, downloading
 * it on first use. Returns the absolute local path to the jar.
 *
 * @returns Absolute path to the cached `scrcpy-server-v{version}.jar` file.
 */
async function ensureScrcpyServerBinary(): Promise<string> {
  const destPath = getServerJarPath();
  if (existsSync(destPath)) {
    return destPath;
  }

  mkdirSync(DATA_DIR, { recursive: true });

  const url = getServerJarDownloadUrl();
  const response = await fetch(url);
  if (!response.ok || !response.body) {
    throw new Error(`Failed to download scrcpy server (${url}): HTTP ${response.status}`);
  }

  const tmpPath = `${destPath}.download`;
  try {
    await pipeline(Readable.fromWeb(response.body as never), createWriteStream(tmpPath));
    await fs.rename(tmpPath, destPath);
  } catch (error) {
    await fs.rm(tmpPath, { force: true }).catch(() => {});
    throw error;
  }

  return destPath;
}

/** Reads the cached scrcpy server jar into memory, downloading it first if needed. */
export async function readScrcpyServerBinary(): Promise<Buffer> {
  const path = await ensureScrcpyServerBinary();
  return fs.readFile(path);
}
