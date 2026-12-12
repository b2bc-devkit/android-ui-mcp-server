use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
/// An AI client (IDE or agent) that may host the MCP server configuration.
pub(crate) struct McpClient {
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

/// User home directory. `USERPROFILE` is honored first so tests can override
/// the platform home; outside Windows the real home normally comes from `HOME`.
pub(crate) fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

/// Per-user application configuration directory:
/// `%APPDATA%` on Windows, `~/Library/Application Support` on macOS and
/// `$XDG_CONFIG_HOME`/`~/.config` on other Unix systems. `APPDATA` is honored
/// first as a test override on every platform.
pub(crate) fn app_config_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("APPDATA") {
        return Some(PathBuf::from(dir));
    }
    #[cfg(windows)]
    {
        None
    }
    #[cfg(target_os = "macos")]
    {
        home_dir().map(|home| home.join("Library").join("Application Support"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|home| home.join(".config")))
    }
}

#[cfg(windows)]
const FALLBACK_APPDATA: &str = "C:\\Users\\user\\AppData\\Roaming";
#[cfg(not(windows))]
const FALLBACK_APPDATA: &str = "/nonexistent-app-config";

#[cfg(windows)]
const FALLBACK_USERPROFILE: &str = "C:\\Users\\user";
#[cfg(not(windows))]
const FALLBACK_USERPROFILE: &str = "/nonexistent-home";

fn appdata() -> PathBuf {
    app_config_dir().unwrap_or_else(|| PathBuf::from(FALLBACK_APPDATA))
}

fn userprofile() -> PathBuf {
    home_dir().unwrap_or_else(|| PathBuf::from(FALLBACK_USERPROFILE))
}

/// Devin CLI config directory — `%APPDATA%\devin` on Windows and
/// `~/.config/devin` (XDG) on macOS/Linux. Returns `None` when the
/// platform's config env vars are unset.
pub(crate) fn devin_config_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("devin"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config").join("devin"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .map(|dir| dir.join("devin"))
    }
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
            id: "devin",
            display_name: "Devin CLI",
            kind: "agent",
            detect_paths: devin_config_dir().into_iter().collect(),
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
pub(crate) fn detect_clients() -> Vec<McpClient> {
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
    #![expect(
        clippy::significant_drop_tightening,
        reason = "EnvGuard is an RAII test guard and must restore process env only at test scope end"
    )]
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
        env.set("HOME", root.path());
        #[cfg(all(unix, not(target_os = "macos")))]
        env.set("XDG_CONFIG_HOME", root.path().join("xdg"));

        let clients = detect_clients();
        assert_eq!(clients.len(), 11);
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
        env.remove("HOME");
        #[cfg(all(unix, not(target_os = "macos")))]
        env.remove("XDG_CONFIG_HOME");

        let clients = detect_clients();
        assert_eq!(clients.len(), 11);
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
        env.set("HOME", profile.path());
        #[cfg(all(unix, not(target_os = "macos")))]
        env.set("XDG_CONFIG_HOME", profile.path().join("xdg"));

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

    #[test]
    fn devin_config_dir_uses_platform_config_home() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        #[cfg(windows)]
        let expected = {
            let appdata = root.path().join("appdata");
            env.set("APPDATA", &appdata);
            appdata.join("devin")
        };
        #[cfg(target_os = "macos")]
        let expected = {
            let home = root.path().join("home");
            env.set("HOME", &home);
            home.join(".config").join("devin")
        };
        #[cfg(all(unix, not(target_os = "macos")))]
        let expected = {
            let xdg = root.path().join("xdg");
            env.set("XDG_CONFIG_HOME", &xdg);
            xdg.join("devin")
        };
        assert_eq!(devin_config_dir(), Some(expected));
    }

    #[test]
    fn devin_config_dir_none_when_env_missing() {
        let mut env = EnvGuard::new();
        env.remove("APPDATA");
        env.remove("HOME");
        #[cfg(all(unix, not(target_os = "macos")))]
        env.remove("XDG_CONFIG_HOME");
        assert_eq!(devin_config_dir(), None);
    }

    #[test]
    #[cfg(all(unix, not(target_os = "macos")))]
    fn devin_config_dir_linux_home_fallback() {
        let mut env = EnvGuard::new();
        let home = tempfile::tempdir().unwrap();
        env.set("HOME", home.path());
        env.remove("XDG_CONFIG_HOME");
        assert_eq!(
            devin_config_dir(),
            Some(home.path().join(".config").join("devin"))
        );
    }
    #[test]
    #[cfg(target_os = "macos")]
    fn app_config_dir_uses_macos_application_support_without_appdata() {
        let mut env = EnvGuard::new();
        let home = tempfile::tempdir().unwrap();
        env.remove("APPDATA");
        env.set("HOME", home.path());
        env.remove("USERPROFILE");
        assert_eq!(
            app_config_dir(),
            Some(home.path().join("Library").join("Application Support"))
        );
        assert_eq!(home_dir(), Some(home.path().to_path_buf()));
    }

    #[test]
    fn app_config_dir_prefers_explicit_appdata_override() {
        let mut env = EnvGuard::new();
        let appdata = tempfile::tempdir().unwrap();
        env.set("APPDATA", appdata.path());
        assert_eq!(app_config_dir(), Some(appdata.path().to_path_buf()));
    }
}
