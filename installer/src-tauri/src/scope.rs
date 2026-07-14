use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallScope {
    #[default]
    CurrentUser,
    AllUsers,
}

impl InstallScope {
    pub fn default_install_dir(self) -> PathBuf {
        match self {
            Self::CurrentUser => std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join("Programs")
                .join("Android UI MCP Server"),
            Self::AllUsers => std::env::var_os("ProgramFiles")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("C:\\Program Files"))
                .join("Android UI MCP Server"),
        }
    }

    pub fn cli_value(self) -> &'static str {
        match self {
            Self::CurrentUser => "current-user",
            Self::AllUsers => "all-users",
        }
    }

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
