use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
/// Installation scope: per-user or all-users (machine-wide).
pub enum InstallScope {
    /// Install for the current user only.
    #[default]
    CurrentUser,
    /// Install for all users on the machine.
    AllUsers,
}

impl InstallScope {
    /// Returns the default installation directory for this scope.
    pub fn default_install_dir(self) -> PathBuf {
        match self {
            Self::CurrentUser => std::env::var_os("LOCALAPPDATA")
                .map_or_else(std::env::temp_dir, PathBuf::from)
                .join("Programs")
                .join("Android UI MCP Server"),
            Self::AllUsers => std::env::var_os("ProgramFiles")
                .map_or_else(|| PathBuf::from("C:\\Program Files"), PathBuf::from)
                .join("Android UI MCP Server"),
        }
    }

    /// Returns the CLI value for this scope (e.g. `"current-user"`).
    pub const fn cli_value(self) -> &'static str {
        match self {
            Self::CurrentUser => "current-user",
            Self::AllUsers => "all-users",
        }
    }

    /// Parses `--scope <value>` from CLI arguments, defaulting to `CurrentUser`.
    pub fn from_args(args: &[String]) -> Self {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::EnvGuard;

    #[test]
    fn cli_value_returns_cli_strings() {
        assert_eq!(InstallScope::CurrentUser.cli_value(), "current-user");
        assert_eq!(InstallScope::AllUsers.cli_value(), "all-users");
    }

    #[test]
    fn default_scope_is_current_user() {
        assert_eq!(InstallScope::default(), InstallScope::CurrentUser);
    }

    #[test]
    fn from_args_parses_all_users() {
        let args = vec![
            "installer".to_string(),
            "--scope".to_string(),
            "all-users".to_string(),
        ];
        assert_eq!(InstallScope::from_args(&args), InstallScope::AllUsers);
    }

    #[test]
    fn from_args_parses_current_user() {
        let args = vec!["--scope".to_string(), "current-user".to_string()];
        assert_eq!(InstallScope::from_args(&args), InstallScope::CurrentUser);
    }

    #[test]
    fn from_args_defaults_to_current_user() {
        assert_eq!(InstallScope::from_args(&[]), InstallScope::CurrentUser);
        // `--scope` without a following value yields no window pair.
        let args = vec!["--scope".to_string()];
        assert_eq!(InstallScope::from_args(&args), InstallScope::CurrentUser);
        // Unknown scope values fall back to the default.
        let args = vec!["--scope".to_string(), "bogus".to_string()];
        assert_eq!(InstallScope::from_args(&args), InstallScope::CurrentUser);
        // Non-flag arguments are skipped when searching for `--scope`.
        let args = vec![
            "other".to_string(),
            "--scope".to_string(),
            "all-users".to_string(),
        ];
        assert_eq!(InstallScope::from_args(&args), InstallScope::AllUsers);
    }

    #[test]
    fn default_install_dir_current_user_uses_local_appdata() {
        let mut env = EnvGuard::new();
        let dir = tempfile::tempdir().unwrap();
        env.set("LOCALAPPDATA", dir.path());
        let install = InstallScope::CurrentUser.default_install_dir();
        assert_eq!(
            install,
            dir.path().join("Programs").join("Android UI MCP Server")
        );
    }

    #[test]
    fn default_install_dir_current_user_falls_back_to_temp_dir() {
        let mut env = EnvGuard::new();
        env.remove("LOCALAPPDATA");
        let install = InstallScope::CurrentUser.default_install_dir();
        assert_eq!(
            install,
            std::env::temp_dir()
                .join("Programs")
                .join("Android UI MCP Server")
        );
    }

    #[test]
    fn default_install_dir_all_users_uses_program_files() {
        let mut env = EnvGuard::new();
        let dir = tempfile::tempdir().unwrap();
        env.set("ProgramFiles", dir.path());
        let install = InstallScope::AllUsers.default_install_dir();
        assert_eq!(install, dir.path().join("Android UI MCP Server"));
    }

    #[test]
    fn default_install_dir_all_users_falls_back_to_program_files() {
        let mut env = EnvGuard::new();
        env.remove("ProgramFiles");
        let install = InstallScope::AllUsers.default_install_dir();
        assert_eq!(
            install,
            PathBuf::from("C:\\Program Files").join("Android UI MCP Server")
        );
    }
}
