use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
/// An AI client (IDE or agent) that may host the MCP server configuration.
pub struct McpClient {
    /// Stable machine identifier (e.g. `"claude-desktop"`).
    pub id: String,
    /// Human-readable client name for the UI.
    pub display_name: String,
    /// Whether the client was detected on this machine.
    pub installed: bool,
    /// Client category: `"ide"` or `"agent"`.
    pub kind: String,
}

struct McpClientDef {
    id: &'static str,
    display_name: &'static str,
    kind: &'static str,
    detect_paths: Vec<PathBuf>,
}

fn appdata() -> PathBuf {
    std::env::var_os("APPDATA").map_or_else(
        || PathBuf::from("C:\\Users\\user\\AppData\\Roaming"),
        PathBuf::from,
    )
}

fn userprofile() -> PathBuf {
    std::env::var_os("USERPROFILE").map_or_else(|| PathBuf::from("C:\\Users\\user"), PathBuf::from)
}

fn get_client_defs() -> Vec<McpClientDef> {
    let appdata = appdata();
    let profile = userprofile();

    vec![
        McpClientDef {
            id: "claude-desktop",
            display_name: "Claude Desktop",
            kind: "agent",
            detect_paths: vec![appdata.join("Claude")],
        },
        McpClientDef {
            id: "claude-code",
            display_name: "Claude Code",
            kind: "agent",
            detect_paths: vec![profile.join(".claude")],
        },
        McpClientDef {
            id: "cursor",
            display_name: "Cursor",
            kind: "ide",
            detect_paths: vec![profile.join(".cursor")],
        },
        McpClientDef {
            id: "windsurf",
            display_name: "Windsurf / Devin",
            kind: "ide",
            detect_paths: vec![profile.join(".codeium").join("windsurf")],
        },
        McpClientDef {
            id: "vscode",
            display_name: "VS Code",
            kind: "ide",
            detect_paths: vec![appdata.join("Code")],
        },
        McpClientDef {
            id: "vscode-insiders",
            display_name: "VS Code Insiders",
            kind: "ide",
            detect_paths: vec![appdata.join("Code - Insiders")],
        },
        McpClientDef {
            id: "antigravity",
            display_name: "Antigravity",
            kind: "ide",
            detect_paths: vec![profile.join(".gemini").join("antigravity")],
        },
        McpClientDef {
            id: "codex",
            display_name: "OpenAI Codex",
            kind: "agent",
            detect_paths: vec![profile.join(".codex")],
        },
        McpClientDef {
            id: "cline",
            display_name: "Cline",
            kind: "agent",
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
            kind: "agent",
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

/// Detects which known AI clients are installed on this machine.
pub fn detect_clients() -> Vec<McpClient> {
    get_client_defs()
        .into_iter()
        .map(|def| McpClient {
            id: def.id.to_string(),
            display_name: def.display_name.to_string(),
            installed: def.detect_paths.iter().any(|p| p.exists()),
            kind: def.kind.to_string(),
        })
        .collect()
}
