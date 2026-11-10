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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::EnvGuard;

    fn installed_flag(clients: &[McpClient], id: &str) -> Option<bool> {
        clients.iter().find(|c| c.id == id).map(|c| c.installed)
    }

    #[test]
    fn detect_clients_reports_all_known_clients() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        env.set("APPDATA", root.path());
        env.set("USERPROFILE", root.path());

        let clients = detect_clients();
        assert_eq!(clients.len(), 10);
        // Nothing exists under the empty tempdir, so nothing is installed.
        assert!(clients.iter().all(|c| !c.installed));

        let claude = clients.iter().find(|c| c.id == "claude-desktop").unwrap();
        assert_eq!(claude.display_name, "Claude Desktop");
        assert_eq!(claude.kind, "agent");
    }

    #[test]
    fn detect_clients_uses_default_paths_when_env_missing() {
        let mut env = EnvGuard::new();
        env.remove("APPDATA");
        env.remove("USERPROFILE");

        let clients = detect_clients();
        assert_eq!(clients.len(), 10);
        // The fallback `C:\Users\user` paths do not exist on test machines.
        assert!(clients.iter().all(|c| !c.installed));
    }

    #[test]
    fn detect_clients_marks_existing_paths_installed() {
        let mut env = EnvGuard::new();
        let appdata = tempfile::tempdir().unwrap();
        let profile = tempfile::tempdir().unwrap();
        env.set("APPDATA", appdata.path());
        env.set("USERPROFILE", profile.path());

        // claude-desktop → <APPDATA>/Claude
        std::fs::create_dir(appdata.path().join("Claude")).unwrap();
        // cursor → <USERPROFILE>/.cursor
        std::fs::create_dir(profile.path().join(".cursor")).unwrap();
        // cline → <APPDATA>/Code/User/globalStorage/saoudrizwan.claude-dev
        // (creating this also makes <APPDATA>/Code exist → vscode detects too)
        std::fs::create_dir_all(
            appdata
                .path()
                .join("Code")
                .join("User")
                .join("globalStorage")
                .join("saoudrizwan.claude-dev"),
        )
        .unwrap();

        let clients = detect_clients();
        assert_eq!(installed_flag(&clients, "claude-desktop"), Some(true));
        assert_eq!(installed_flag(&clients, "cursor"), Some(true));
        assert_eq!(installed_flag(&clients, "cline"), Some(true));
        assert_eq!(installed_flag(&clients, "vscode"), Some(true));
        assert_eq!(installed_flag(&clients, "vscode-insiders"), Some(false));
        assert_eq!(installed_flag(&clients, "codex"), Some(false));
        assert_eq!(installed_flag(&clients, "roo-code"), Some(false));
    }
}
