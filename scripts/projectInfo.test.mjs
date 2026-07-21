import { describe, expect, it } from 'vitest';
import {
  APP_PACKAGE_ZIP,
  GITHUB_OWNER,
  GITHUB_REPO,
  GITHUB_URL,
  INSTALLER_NAME_TEMPLATE,
  releaseUrl,
  SCOOP_MANIFEST,
  WINGET_PACKAGE_ID,
} from './projectInfo.mjs';

const WINGET_PACKAGE_ID_RE = /^[a-z]+\.[A-Z][A-Za-z]+$/;

describe('projectInfo', () => {
  it('GITHUB_URL is composed from owner + repo', () => {
    expect(GITHUB_URL).toBe(`https://github.com/${GITHUB_OWNER}/${GITHUB_REPO}`);
  });

  it('GITHUB_OWNER and GITHUB_REPO are non-empty', () => {
    expect(GITHUB_OWNER.length).toBeGreaterThan(0);
    expect(GITHUB_REPO.length).toBeGreaterThan(0);
  });

  it('WINGET_PACKAGE_ID follows publisher.package format', () => {
    expect(WINGET_PACKAGE_ID).toMatch(WINGET_PACKAGE_ID_RE);
  });

  it('SCOOP_MANIFEST ends with .json', () => {
    expect(SCOOP_MANIFEST.endsWith('.json')).toBe(true);
  });

  it('INSTALLER_NAME_TEMPLATE is non-empty', () => {
    expect(INSTALLER_NAME_TEMPLATE.length).toBeGreaterThan(0);
  });

  it('APP_PACKAGE_ZIP is the expected filename', () => {
    expect(APP_PACKAGE_ZIP).toBe('app-package.zip');
  });

  describe('releaseUrl', () => {
    it('builds a release download URL', () => {
      expect(releaseUrl('3.0.0', 'app-package.zip')).toBe(
        `${GITHUB_URL}/releases/download/v3.0.0/app-package.zip`,
      );
    });

    it('handles pre-release versions', () => {
      expect(releaseUrl('3.1.0-rc.1', 'asset.exe')).toBe(
        `${GITHUB_URL}/releases/download/v3.1.0-rc.1/asset.exe`,
      );
    });

    it('handles installer artifact names', () => {
      expect(releaseUrl('3.0.0', 'Android-UI-MCP-Server-Setup-3.0.0.exe')).toBe(
        `${GITHUB_URL}/releases/download/v3.0.0/Android-UI-MCP-Server-Setup-3.0.0.exe`,
      );
    });
  });
});
