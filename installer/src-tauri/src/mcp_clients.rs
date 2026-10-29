// MCP client detection checks application installation directories rather
// than MCP configuration files to determine which AI tools are available.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct McpClient {
    pub(crate) id: String,
    pub(crate) display_name: String,
    pub(crate) installed: bool,
}

/// Definition of an MCP client — how to detect if it's installed.
struct McpClientDef {
    id: &'static str,
    display_name: &'static str,
    /// Paths to check — if any exists, the client is considered installed.
    detect_paths: Vec<PathBuf>,
}

/// Get the APPDATA environment variable as a PathBuf (Windows) or the
/// equivalent config directory on macOS/Linux.
fn appdata() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA").map_or_else(
            || PathBuf::from("C:\\Users\\user\\AppData\\Roaming"),
            PathBuf::from,
        )
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map_or_else(|| PathBuf::from("/Users/user"), PathBuf::from)
            .join("Library")
            .join("Application Support")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME").map_or_else(
            || {
                std::env::var_os("HOME")
                    .map_or_else(|| PathBuf::from("/home/user"), PathBuf::from)
                    .join(".config")
            },
            PathBuf::from,
        )
    }
}

/// Get the USERPROFILE environment variable as a PathBuf (Windows) or the
/// home directory on macOS/Linux.
fn userprofile() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("USERPROFILE")
            .map_or_else(|| PathBuf::from("C:\\Users\\user"), PathBuf::from)
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME").map_or_else(
            || {
                PathBuf::from(if cfg!(target_os = "macos") {
                    "/Users/user"
                } else {
                    "/home/user"
                })
            },
            PathBuf::from,
        )
    }
}

/// All supported MCP clients and their installation detection paths.
fn get_client_defs() -> Vec<McpClientDef> {
    let appdata = appdata();
    let profile = userprofile();

    vec![
        McpClientDef {
            id: "claude-desktop",
            display_name: "Claude Desktop",
            detect_paths: vec![appdata.join("Claude")],
        },
        McpClientDef {
            id: "claude-code",
            display_name: "Claude Code",
            detect_paths: vec![profile.join(".claude")],
        },
        McpClientDef {
            id: "cursor",
            display_name: "Cursor",
            detect_paths: vec![profile.join(".cursor")],
        },
        McpClientDef {
            id: "windsurf",
            display_name: "Windsurf / Devin",
            detect_paths: vec![profile.join(".codeium").join("windsurf")],
        },
        McpClientDef {
            id: "vscode",
            display_name: "VS Code",
            detect_paths: vec![appdata.join("Code")],
        },
        McpClientDef {
            id: "vscode-insiders",
            display_name: "VS Code Insiders",
            detect_paths: vec![appdata.join("Code - Insiders")],
        },
        McpClientDef {
            id: "antigravity",
            display_name: "Antigravity",
            detect_paths: vec![profile.join(".gemini").join("antigravity")],
        },
        McpClientDef {
            id: "codex",
            display_name: "OpenAI Codex",
            detect_paths: vec![profile.join(".codex")],
        },
        McpClientDef {
            id: "cline",
            display_name: "Cline",
            detect_paths: vec![
                appdata
                    .join("Code")
                    .join("User")
                    .join("globalStorage")
                    .join("saoudrizwan.claude-dev"),
                appdata
                    .join("Code - Insiders")
                    .join("User")
                    .join("globalStorage")
                    .join("saoudrizwan.claude-dev"),
            ],
        },
        McpClientDef {
            id: "roo-code",
            display_name: "Roo Code",
            detect_paths: vec![
                appdata
                    .join("Code")
                    .join("User")
                    .join("globalStorage")
                    .join("rooveterinaryinc.roo-cline"),
                appdata
                    .join("Code - Insiders")
                    .join("User")
                    .join("globalStorage")
                    .join("rooveterinaryinc.roo-cline"),
            ],
        },
    ]
}

/// Detect all MCP clients — returns a list with installed status.
pub(crate) fn detect_clients() -> Vec<McpClient> {
    get_client_defs()
        .into_iter()
        .map(|def| McpClient {
            id: def.id.to_string(),
            display_name: def.display_name.to_string(),
            installed: def.detect_paths.iter().any(|p| p.exists()),
        })
        .collect()
}
