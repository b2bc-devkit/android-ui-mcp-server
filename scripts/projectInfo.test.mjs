import { describe, expect, it } from 'vitest';
import {
  GITHUB_OWNER,
  GITHUB_REPO,
  GITHUB_URL,
  macosAssetName,
  releaseUrl,
  windowsAssetName,
} from './projectInfo.mjs';

describe('projectInfo', () => {
  it('points at the b2bc-devkit repository', () => {
    expect(GITHUB_URL).toBe(`https://github.com/${GITHUB_OWNER}/${GITHUB_REPO}`);
    expect(GITHUB_OWNER).toBe('b2bc-devkit');
    expect(GITHUB_REPO).toBe('android-ui-mcp-server');
  });

  it('names the universal macOS asset deterministically', () => {
    expect(macosAssetName('3.0.0')).toBe('Android-UI-MCP-Server-3.0.0-macos-universal.tar.gz');
  });

  it('names the Windows x64 asset deterministically', () => {
    expect(windowsAssetName('3.0.0')).toBe('Android-UI-MCP-Server-3.0.0-windows-x64.zip');
  });

  it('builds release download URLs', () => {
    expect(releaseUrl('3.1.0-rc.1', 'asset.zip')).toBe(
      `${GITHUB_URL}/releases/download/v3.1.0-rc.1/asset.zip`,
    );
  });
});
