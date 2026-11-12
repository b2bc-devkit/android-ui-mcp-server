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

    /// Only the Windows registry implementation consumes this; kept
    /// compiled everywhere for the cross-platform `cli_values` test.
    #[allow(
        dead_code,
        reason = "consumed by the Windows registry implementation and unit tests"
    )]
    pub(crate) const fn cli_value(self) -> &'static str {
        match self {
            Self::CurrentUser => "current-user",
            Self::AllUsers => "all-users",
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use crate::test_support::EnvVar;
    use crate::test_support::test_lock;

    #[test]
    fn cli_values() {
        let _guard = test_lock();
        assert_eq!(InstallScope::CurrentUser.cli_value(), "current-user");
        assert_eq!(InstallScope::AllUsers.cli_value(), "all-users");
    }

    #[test]
    fn serde_uses_camel_case() {
        let _guard = test_lock();
        assert_eq!(
            serde_json::to_string(&InstallScope::CurrentUser).unwrap(),
            "\"currentUser\""
        );
        assert_eq!(
            serde_json::to_string(&InstallScope::AllUsers).unwrap(),
            "\"allUsers\""
        );
        assert_eq!(
            serde_json::from_str::<InstallScope>("\"currentUser\"").unwrap(),
            InstallScope::CurrentUser
        );
        assert_eq!(
            serde_json::from_str::<InstallScope>("\"allUsers\"").unwrap(),
            InstallScope::AllUsers
        );
        assert_eq!(InstallScope::default(), InstallScope::CurrentUser);
    }

    #[cfg(windows)]
    #[test]
    fn current_user_prefers_localappdata() {
        let _guard = test_lock();
        let dir = crate::test_support::temp_dir("scope-cu");
        let _local = EnvVar::set("LOCALAPPDATA", dir.path());
        let _profile = EnvVar::set("USERPROFILE", dir.path().join("profile"));
        assert_eq!(
            InstallScope::CurrentUser.default_install_dir(),
            dir.path().join("Programs").join("Android UI MCP Server")
        );
    }

    #[cfg(windows)]
    #[test]
    fn current_user_falls_back_to_userprofile() {
        let _guard = test_lock();
        let dir = crate::test_support::temp_dir("scope-cufb");
        let _local = EnvVar::unset("LOCALAPPDATA");
        let _profile = EnvVar::set("USERPROFILE", dir.path());
        assert_eq!(
            InstallScope::CurrentUser.default_install_dir(),
            dir.path()
                .join("AppData")
                .join("Local")
                .join("Programs")
                .join("Android UI MCP Server")
        );
    }

    #[cfg(windows)]
    #[test]
    fn current_user_falls_back_to_default_profile() {
        let _guard = test_lock();
        let _local = EnvVar::unset("LOCALAPPDATA");
        let _profile = EnvVar::unset("USERPROFILE");
        assert_eq!(
            InstallScope::CurrentUser.default_install_dir(),
            PathBuf::from("C:\\Users\\Default")
                .join("Programs")
                .join("Android UI MCP Server")
        );
    }

    #[cfg(windows)]
    #[test]
    fn all_users_uses_program_files() {
        let _guard = test_lock();
        let dir = crate::test_support::temp_dir("scope-au");
        let _pf = EnvVar::set("ProgramFiles", dir.path());
        assert_eq!(
            InstallScope::AllUsers.default_install_dir(),
            dir.path().join("Android UI MCP Server")
        );
    }

    #[cfg(windows)]
    #[test]
    fn all_users_falls_back_to_program_files() {
        let _guard = test_lock();
        let _pf = EnvVar::unset("ProgramFiles");
        assert_eq!(
            InstallScope::AllUsers.default_install_dir(),
            PathBuf::from("C:\\Program Files").join("Android UI MCP Server")
        );
    }
}
