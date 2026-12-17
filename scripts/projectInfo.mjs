/// Centralized project metadata used by release/publish scripts.

export const GITHUB_OWNER = 'b2bc-devkit';
export const GITHUB_REPO = 'android-ui-mcp-server';
export const GITHUB_URL = `https://github.com/${GITHUB_OWNER}/${GITHUB_REPO}`;
export const ASSET_PREFIX = 'Android-UI-MCP-Server';

export function macosAssetName(version) {
  return `${ASSET_PREFIX}-${version}-macos-universal.tar.gz`;
}

export function windowsAssetName(version) {
  return `${ASSET_PREFIX}-${version}-windows-x64.zip`;
}

export function linuxAssetName(version) {
  return `${ASSET_PREFIX}-${version}-linux-x64.tar.gz`;
}

/// Build the browser-facing GitHub release download URL for a versioned asset.
export function releaseUrl(version, asset) {
  return `${GITHUB_URL}/releases/download/v${version}/${asset}`;
}
