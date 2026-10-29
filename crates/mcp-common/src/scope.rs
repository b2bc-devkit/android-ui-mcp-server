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
