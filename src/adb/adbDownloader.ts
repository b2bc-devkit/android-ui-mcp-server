/**
 * Runtime ADB downloader.
 *
 * Downloads the official Android platform-tools package (which contains the
 * `adb` binary) from Google's servers, extracts it to a persistent local
 * directory, and returns the absolute path to the `adb` executable.
 *
 * This allows the MCP server to work even when ADB is not pre-installed on
 * the user's system — the admin UI shows a "Download ADB" button that
 * triggers this flow.
 */

import { createWriteStream, existsSync, mkdirSync, readdirSync, rmSync, statSync } from 'node:fs';
import { homedir, platform, tmpdir } from 'node:os';
import { join } from 'node:path';
import AdmZip from 'adm-zip';

/** Root directory for downloaded platform-tools: `~/.android-mcp-server/` */
const DATA_DIR = join(homedir(), '.android-mcp-server');

/** Directory where platform-tools are extracted: `~/.android-mcp-server/platform-tools/` */
const PLATFORM_TOOLS_DIR = join(DATA_DIR, 'platform-tools');

/** Progress callback type for download reporting. */
export type DownloadProgressCallback = (info: {
  stage: 'downloading' | 'extracting' | 'starting' | 'done' | 'error';
  progress?: number;
  message?: string;
}) => void;

/**
 * Returns the official platform-tools download URL for the current platform.
 * @returns The ZIP download URL.
 */
function getPlatformToolsUrl(): string {
  const base = 'https://dl.google.com/android/repository/platform-tools-latest';
  switch (platform()) {
    case 'win32':
      return `${base}-windows.zip`;
    case 'darwin':
      return `${base}-darwin.zip`;
    default:
      return `${base}-linux.zip`;
  }
}

/**
 * Returns the expected name of the ADB binary for the current platform.
 * @returns `'adb.exe'` on Windows, `'adb'` otherwise.
 */
function getAdbBinaryName(): string {
  return platform() === 'win32' ? 'adb.exe' : 'adb';
}

/**
 * Returns the absolute path to the downloaded ADB binary, if it exists.
 * @returns The path to the adb binary, or `null` if not found.
 */
export function getDownloadedAdbPath(): string | null {
  const adbPath = join(PLATFORM_TOOLS_DIR, getAdbBinaryName());
  if (existsSync(adbPath)) {
    return adbPath;
  }
  return null;
}

/**
 * Downloads a file from the given URL to a temporary file, reporting progress
 * via the optional callback.
 *
 * @param url - The URL to download from.
 * @param destPath - The destination file path.
 * @param onProgress - Optional progress callback (0-100).
 */
async function downloadFile(
  url: string,
  destPath: string,
  onProgress?: (progress: number) => void,
): Promise<void> {
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`Download failed: HTTP ${response.status} ${response.statusText}`);
  }

  const contentLength = Number(response.headers.get('content-length') || 0);
  const body = response.body;
  if (!body) {
    throw new Error('Download failed: no response body');
  }

  const fileStream = createWriteStream(destPath);
  let receivedBytes = 0;
  let lastReportedProgress = -1;

  const reader = body.getReader();
  const writer = fileStream;

  try {
    // eslint-disable-next-line no-constant-condition
    while (true) {
      // biome-ignore lint/performance/noAwaitInLoops: sequential stream reading required
      const { done, value } = await reader.read();
      if (done) break;

      await new Promise<void>((resolve, reject) => {
        writer.write(value, (err: Error | null | undefined) => {
          if (err) reject(err);
          else resolve();
        });
      });

      receivedBytes += value.length;
      if (onProgress && contentLength > 0) {
        const progress = Math.round((receivedBytes / contentLength) * 100);
        if (progress !== lastReportedProgress) {
          lastReportedProgress = progress;
          onProgress(progress);
        }
      }
    }
  } finally {
    await new Promise<void>((resolve) => writer.end(() => resolve()));
  }
}

/**
 * Verifies that the extracted platform-tools directory contains the ADB binary.
 * @param extractDir - The directory where platform-tools were extracted.
 * @returns The absolute path to the adb binary.
 * @throws If the adb binary is not found in the expected location.
 */
function verifyAdbBinary(extractDir: string): string {
  const adbPath = join(extractDir, getAdbBinaryName());
  if (!existsSync(adbPath)) {
    // On some platforms the zip might extract to a subdirectory — search for it.
    const entries = readdirSync(extractDir);
    for (const entry of entries) {
      const candidate = join(extractDir, entry, getAdbBinaryName());
      if (existsSync(candidate)) {
        return candidate;
      }
    }
    throw new Error(`ADB binary not found in extracted platform-tools at ${extractDir}`);
  }
  return adbPath;
}

/**
 * Downloads and installs the Android platform-tools (containing `adb`) from
 * Google's official servers.
 *
 * The platform-tools are extracted to `~/.android-mcp-server/platform-tools/`.
 * If the directory already exists and contains a valid adb binary, the download
 * is skipped (idempotent).
 *
 * @param onProgress - Optional callback for progress reporting.
 * @returns The absolute path to the downloaded `adb` binary.
 * @throws If the download or extraction fails.
 */
export async function downloadAndInstallAdb(
  onProgress?: DownloadProgressCallback,
): Promise<string> {
  // Idempotent: if already downloaded, return the existing path.
  const existing = getDownloadedAdbPath();
  if (existing) {
    onProgress?.({ stage: 'done', message: 'ADB already installed', progress: 100 });
    return existing;
  }

  const url = getPlatformToolsUrl();
  const tempZip = join(tmpdir(), `platform-tools-${Date.now()}.zip`);

  try {
    // ── Download ────────────────────────────────────────────────────────
    onProgress?.({ stage: 'downloading', progress: 0, message: 'Downloading platform-tools...' });
    await downloadFile(url, tempZip, (progress) => {
      onProgress?.({
        stage: 'downloading',
        progress,
        message: `Downloading platform-tools... ${progress}%`,
      });
    });

    // Verify the file was downloaded (non-empty)
    const zipStat = statSync(tempZip);
    if (zipStat.size < 1024) {
      throw new Error(
        `Downloaded file is too small (${zipStat.size} bytes) — likely an error page`,
      );
    }

    // ── Extract ─────────────────────────────────────────────────────────
    onProgress?.({ stage: 'extracting', message: 'Extracting platform-tools...' });

    // Clear any stale platform-tools directory
    if (existsSync(PLATFORM_TOOLS_DIR)) {
      rmSync(PLATFORM_TOOLS_DIR, { recursive: true, force: true });
    }
    mkdirSync(DATA_DIR, { recursive: true });

    const zip = new AdmZip(tempZip);
    zip.extractAllTo(DATA_DIR, true);

    // Verify extraction
    const adbPath = verifyAdbBinary(PLATFORM_TOOLS_DIR);

    // Make adb executable on Unix-like systems
    if (platform() !== 'win32') {
      try {
        const { execa } = await import('execa');
        await execa('chmod', ['+x', adbPath]);
      } catch {
        // Non-fatal — chmod might fail on some filesystems
      }
    }

    onProgress?.({
      stage: 'done',
      message: 'Platform-tools installed successfully',
      progress: 100,
    });
    return adbPath;
  } finally {
    // Clean up the temp ZIP file
    try {
      if (existsSync(tempZip)) {
        rmSync(tempZip, { force: true });
      }
    } catch {
      // Non-fatal cleanup error
    }
  }
}
