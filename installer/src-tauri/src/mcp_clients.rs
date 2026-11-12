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
            id: "devin",
            display_name: "Devin CLI",
            detect_paths: devin_config_dir().into_iter().collect(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{EnvVar, test_lock};
    use std::fs;

    /// Redirects the platform config/home env vars at a fresh temp dir so
    /// detection is deterministic. Returns the temp root, the effective
    /// `appdata()`/`userprofile()` dirs tests should populate, and the
    /// env guards (kept alive for the test's duration).
    fn redirect_env(tag: &str) -> (tempfile::TempDir, PathBuf, PathBuf, Vec<EnvVar>) {
        let root = crate::test_support::temp_dir(tag);
        let mut guards = Vec::new();
        #[cfg(windows)]
        {
            let appdata = root.path().join("AppData").join("Roaming");
            let profile = root.path().join("Profile");
            guards.push(EnvVar::set("APPDATA", &appdata));
            guards.push(EnvVar::set("USERPROFILE", &profile));
            (root, appdata, profile, guards)
        }
        #[cfg(target_os = "macos")]
        {
            let home = root.path().join("Home");
            guards.push(EnvVar::set("HOME", &home));
            let appdata = home.join("Library").join("Application Support");
            (root, appdata, home, guards)
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let home = root.path().join("home");
            let xdg = root.path().join("xdg");
            guards.push(EnvVar::set("HOME", &home));
            guards.push(EnvVar::set("XDG_CONFIG_HOME", &xdg));
            (root, xdg, home, guards)
        }
    }

    #[test]
    fn detects_no_clients_when_dirs_missing() {
        let _guard = test_lock();
        let (_root, _appdata, _profile, _guards) = redirect_env("mcp-none");
        let clients = detect_clients();
        assert_eq!(clients.len(), 11);
        assert!(clients.iter().all(|c| !c.installed));
        assert!(clients.iter().any(|c| c.id == "claude-desktop"));
        assert!(clients.iter().any(|c| c.id == "roo-code"));
    }

    #[test]
    fn detects_installed_clients_by_directory() {
        let _guard = test_lock();
        let (_root, appdata, profile, _guards) = redirect_env("mcp-some");

        // Create a representative subset of detection paths.
        fs::create_dir_all(appdata.join("Claude")).unwrap();
        fs::create_dir_all(profile.join(".claude")).unwrap();
        fs::create_dir_all(profile.join(".cursor")).unwrap();
        fs::create_dir_all(
            appdata
                .join("Code - Insiders")
                .join("User")
                .join("globalStorage")
                .join("saoudrizwan.claude-dev"),
        )
        .unwrap();

        let clients = detect_clients();
        let installed: Vec<&str> = clients
            .iter()
            .filter(|c| c.installed)
            .map(|c| c.id.as_str())
            .collect();
        // "Code - Insiders" also marks vscode-insiders itself as installed.
        assert_eq!(
            installed,
            [
                "claude-desktop",
                "claude-code",
                "cursor",
                "vscode-insiders",
                "cline"
            ]
        );
    }

    #[test]
    fn detects_all_clients_when_all_dirs_exist() {
        let _guard = test_lock();
        let (_root, appdata, profile, _guards) = redirect_env("mcp-all");

        let dirs = [
            appdata.join("Claude"),
            profile.join(".claude"),
            profile.join(".cursor"),
            profile.join(".codeium").join("windsurf"),
            appdata.join("Code"),
            appdata.join("Code - Insiders"),
            profile.join(".gemini").join("antigravity"),
            profile.join(".codex"),
            appdata
                .join("Code")
                .join("User")
                .join("globalStorage")
                .join("saoudrizwan.claude-dev"),
            appdata
                .join("Code - Insiders")
                .join("User")
                .join("globalStorage")
                .join("rooveterinaryinc.roo-cline"),
            devin_config_dir().unwrap(),
        ];
        for dir in &dirs {
            fs::create_dir_all(dir).unwrap();
        }

        let clients = detect_clients();
        assert_eq!(clients.len(), 11);
        assert!(clients.iter().all(|c| c.installed));
    }

    #[test]
    fn falls_back_when_env_missing() {
        let _guard = test_lock();
        #[cfg(windows)]
        {
            let _ag = EnvVar::unset("APPDATA");
            let _pg = EnvVar::unset("USERPROFILE");
            assert_eq!(
                appdata(),
                PathBuf::from("C:\\Users\\user\\AppData\\Roaming")
            );
            assert_eq!(userprofile(), PathBuf::from("C:\\Users\\user"));
        }
        #[cfg(not(windows))]
        {
            let _hg = EnvVar::unset("HOME");
            #[cfg(all(unix, not(target_os = "macos")))]
            let _xg = EnvVar::unset("XDG_CONFIG_HOME");
            // Fallback dirs under fake user homes do not exist.
            assert!(detect_clients().iter().all(|c| !c.installed));
        }
    }

    #[test]
    fn get_client_defs_covers_every_client() {
        let _guard = test_lock();
        let (_root, _appdata, _profile, _guards) = redirect_env("mcp-defs");
        let defs = get_client_defs();
        assert_eq!(defs.len(), 11);
        assert!(defs.iter().all(|d| !d.detect_paths.is_empty()));
    }

    #[test]
    fn devin_config_dir_uses_platform_config_home() {
        let _guard = test_lock();
        let (_root, appdata, home, _guards) = redirect_env("mcp-devin");
        let expected = if cfg!(target_os = "macos") {
            home.join(".config").join("devin")
        } else {
            appdata.join("devin")
        };
        assert_eq!(devin_config_dir(), Some(expected));
    }

    #[test]
    fn devin_config_dir_none_when_env_missing() {
        let _guard = test_lock();
        #[cfg(windows)]
        let _ag = EnvVar::unset("APPDATA");
        #[cfg(target_os = "macos")]
        let _hg = EnvVar::unset("HOME");
        #[cfg(all(unix, not(target_os = "macos")))]
        let (_hg, _xg) = (EnvVar::unset("HOME"), EnvVar::unset("XDG_CONFIG_HOME"));
        assert_eq!(devin_config_dir(), None);
    }

    #[test]
    #[cfg(all(unix, not(target_os = "macos")))]
    fn devin_config_dir_linux_home_fallback() {
        let _guard = test_lock();
        let home = crate::test_support::temp_dir("mcp-devin-home");
        let _hg = EnvVar::set("HOME", home.path());
        let _xg = EnvVar::unset("XDG_CONFIG_HOME");
        assert_eq!(
            devin_config_dir(),
            Some(home.path().join(".config").join("devin"))
        );
    }
}
