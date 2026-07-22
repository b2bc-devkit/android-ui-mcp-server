//! Project metadata — GitHub owner/repo, installer artifact names.
//!
//! Centralizes hardcoded values so they can be changed in one place.
//! Used by the installer's download module and the publish scripts
//! (via the `scripts/projectInfo.mjs` mirror).

/// GitHub owner of the source repository.
pub const GITHUB_OWNER: &str = "marcin-uliasz";

/// GitHub repository name.
pub const GITHUB_REPO: &str = "android-ui-mcp-server";

/// Full GitHub URL: `https://github.com/marcin-uliasz/android-ui-mcp-server`.
pub const GITHUB_URL: &str = "https://github.com/marcin-uliasz/android-ui-mcp-server";

/// Winget package identifier (used in manifest filenames and registry).
pub const WINGET_PACKAGE_ID: &str = "marcinuliasz.AndroidMCPServer";

/// Scoop manifest filename.
pub const SCOOP_MANIFEST: &str = "android-mcp-server.json";

/// Installer artifact name template: `Android-UI-MCP-Server-Setup-{version}.exe`.
pub const INSTALLER_NAME_TEMPLATE: &str = "Android-UI-MCP-Server-Setup";

/// App package zip filename (embedded in offline installer, downloaded by online).
pub const APP_PACKAGE_ZIP: &str = "app-package.zip";

/// Build the GitHub release download URL for a given version + asset filename.
///
/// Example: `release_url("3.0.0", "app-package.zip")` →
/// `https://github.com/marcin-uliasz/android-ui-mcp-server/releases/download/v3.0.0/app-package.zip`
#[must_use]
pub fn release_url(version: &str, asset: &str) -> String {
    log::trace!("release_url(version={version}, asset={asset})");
    format!("{GITHUB_URL}/releases/download/v{version}/{asset}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_url_formats_correctly() {
        assert_eq!(
            release_url("3.0.0", "app-package.zip"),
            "https://github.com/marcin-uliasz/android-ui-mcp-server/releases/download/v3.0.0/app-package.zip"
        );
    }

    #[test]
    fn release_url_handles_pre_release_versions() {
        assert_eq!(
            release_url("3.1.0-rc.1", "Android-UI-MCP-Server-Setup-3.1.0-rc.1.exe"),
            "https://github.com/marcin-uliasz/android-ui-mcp-server/releases/download/v3.1.0-rc.1/Android-UI-MCP-Server-Setup-3.1.0-rc.1.exe"
        );
    }

    #[test]
    fn github_url_is_well_formed() {
        assert!(GITHUB_URL.starts_with("https://github.com/"));
        assert!(GITHUB_URL.contains(GITHUB_OWNER));
        assert!(GITHUB_URL.contains(GITHUB_REPO));
    }

    #[test]
    fn winget_package_id_matches_manifest_filenames() {
        // The Winget manifests are named `<PACKAGE_ID>.yaml`,
        // `<PACKAGE_ID>.installer.yaml`, `<PACKAGE_ID>.locale.en-US.yaml`.
        assert!(WINGET_PACKAGE_ID.starts_with("marcinuliasz."));
    }
}
