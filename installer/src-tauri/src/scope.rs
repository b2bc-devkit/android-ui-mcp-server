use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum InstallScope {
    #[default]
    CurrentUser,
    AllUsers,
}

impl InstallScope {
    pub(crate) fn default_install_dir(self) -> PathBuf {
        match self {
            Self::CurrentUser => current_user_install_dir(),
            Self::AllUsers => all_users_install_dir(),
        }
    }

    #[expect(
        dead_code,
        reason = "kept for parity with the mcp-common implementation; unused in the installer"
    )]
    pub(crate) const fn cli_value(self) -> &'static str {
        match self {
            Self::CurrentUser => "current-user",
            Self::AllUsers => "all-users",
        }
    }

    pub(crate) fn from_args(args: &[String]) -> Self {
        args.windows(2)
            .find(|pair| pair[0] == "--scope")
            .and_then(|pair| match pair[1].as_str() {
                "all-users" => Some(Self::AllUsers),
                "current-user" => Some(Self::CurrentUser),
                _ => None,
            })
            .unwrap_or_default()
    }
}

#[cfg(windows)]
fn current_user_install_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map_or_else(
            || {
                // Fallback: derive from USERPROFILE if LOCALAPPDATA is missing.
                std::env::var_os("USERPROFILE")
                    .map(PathBuf::from)
                    .map_or_else(
                        || PathBuf::from("C:\\Users\\Default"),
                        |p| p.join("AppData").join("Local"),
                    )
            },
            PathBuf::from,
        )
        .join("Programs")
        .join("Android UI MCP Server")
}

#[cfg(windows)]
fn all_users_install_dir() -> PathBuf {
    std::env::var_os("ProgramFiles")
        .map_or_else(|| PathBuf::from("C:\\Program Files"), PathBuf::from)
        .join("Android UI MCP Server")
}

#[cfg(target_os = "macos")]
fn current_user_install_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map_or_else(|| PathBuf::from("/Applications"), PathBuf::from)
        .join("Applications")
        .join("Android UI MCP Server")
}

#[cfg(target_os = "macos")]
fn all_users_install_dir() -> PathBuf {
    PathBuf::from("/Applications").join("Android UI MCP Server")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn current_user_install_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map_or_else(|| PathBuf::from("/opt"), PathBuf::from)
        .join(".local")
        .join("share")
        .join("android-ui-mcp-server")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn all_users_install_dir() -> PathBuf {
    PathBuf::from("/opt").join("android-ui-mcp-server")
}
