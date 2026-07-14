use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
pub struct McpClient {
    pub id: String,
    pub display_name: String,
    pub installed: bool,
}

struct McpClientDef {
    id: &'static str,
    display_name: &'static str,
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
            detect_paths: vec![appdata
                .join("Code")
                .join("User")
                .join("globalStorage")
                .join("saoudrizwan.claude-dev")],
        },
        McpClientDef {
            id: "roo-code",
            display_name: "Roo Code",
            detect_paths: vec![appdata
                .join("Code")
                .join("User")
                .join("globalStorage")
                .join("rooveterinaryinc.roo-cline")],
        },
    ]
}

pub fn detect_clients() -> Vec<McpClient> {
    get_client_defs()
        .into_iter()
        .map(|def| McpClient {
            id: def.id.to_string(),
            display_name: def.display_name.to_string(),
            installed: def.detect_paths.iter().any(|p| p.exists()),
        })
        .collect()
}
