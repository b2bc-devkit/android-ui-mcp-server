/// Centralized project metadata — mirror of `crates/mcp-common/src/project_info.rs`.
///
/// Used by publish scripts (publishScoop.mjs, publishWinget.mjs) so the GitHub
/// owner/repo and Winget package ID live in one place.

export const GITHUB_OWNER = 'marcin-uliasz';
export const GITHUB_REPO = 'android-ui-mcp-server';
export const GITHUB_URL = `https://github.com/${GITHUB_OWNER}/${GITHUB_REPO}`;
export const WINGET_PACKAGE_ID = 'marcinuliasz.AndroidMCPServer';
export const SCOOP_MANIFEST = 'android-mcp-server.json';
export const INSTALLER_NAME_TEMPLATE = 'Android-UI-MCP-Server-Setup';
export const APP_PACKAGE_ZIP = 'app-package.zip';

/// Build the GitHub release download URL for a given version + asset filename.
export function releaseUrl(version, asset) {
  return `${GITHUB_URL}/releases/download/v${version}/${asset}`;
}
