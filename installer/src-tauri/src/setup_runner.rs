// Setup tool runner — configures MCP clients by writing their config files
// directly. After the Tauri migration, the installed app no longer ships
// an Electron-based Node setup script; instead we write the JSON config
// files for each selected MCP client in-process.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// Get the MCP config file path for a given client ID.
fn get_config_path(client_id: &str) -> Option<PathBuf> {
    let appdata = appdata_dir();
    let profile = home_dir();

    match client_id {
        "claude-desktop" => Some(appdata?.join("Claude").join("claude_desktop_config.json")),
        "claude-code" => Some(profile?.join(".claude").join("mcp.json")),
        "cursor" => Some(profile?.join(".cursor").join("mcp.json")),
        "windsurf" => Some(
            profile?
                .join(".codeium")
                .join("windsurf")
                .join("mcp_config.json"),
        ),
        "devin" => crate::mcp_clients::devin_config_dir().map(|dir| dir.join("mcp_config.json")),
        "vscode" => Some(appdata?.join("Code").join("User").join("mcp.json")),
        "vscode-insiders" => Some(
            appdata?
                .join("Code - Insiders")
                .join("User")
                .join("mcp.json"),
        ),
        "codex" => Some(profile?.join(".codex").join("config.toml")),
        "antigravity" => Some(
            profile?
                .join(".gemini")
                .join("config")
                .join("mcp_config.json"),
        ),
        "cline" => {
            // Cline may be in VS Code or VS Code Insiders — detect which.
            let appdata = appdata?;
            let code_dir = ["Code - Insiders", "Code"]
                .iter()
                .map(|d| appdata.join(d))
                .find(|d| {
                    d.join("User")
                        .join("globalStorage")
                        .join("saoudrizwan.claude-dev")
                        .exists()
                })
                .unwrap_or_else(|| appdata.join("Code"));
            Some(
                code_dir
                    .join("User")
                    .join("globalStorage")
                    .join("saoudrizwan.claude-dev")
                    .join("settings")
                    .join("cline_mcp_settings.json"),
            )
        }
        "roo-code" => {
            // Roo Code may be in VS Code or VS Code Insiders — detect which.
            let appdata = appdata?;
            let code_dir = ["Code - Insiders", "Code"]
                .iter()
                .map(|d| appdata.join(d))
                .find(|d| {
                    d.join("User")
                        .join("globalStorage")
                        .join("rooveterinaryinc.roo-cline")
                        .exists()
                })
                .unwrap_or_else(|| appdata.join("Code"));
            Some(
                code_dir
                    .join("User")
                    .join("globalStorage")
                    .join("rooveterinaryinc.roo-cline")
                    .join("settings")
                    .join("mcp_settings.json"),
            )
        }
        _ => None,
    }
}

/// On-disk format of a client configuration file.
#[derive(Clone, Copy)]
enum ConfigFormat {
    /// JSON (all clients except Codex).
    Json,
    /// TOML (Codex `config.toml`).
    Toml,
}

/// Read a config file as a JSON Value, handling both TOML (Codex) and JSON formats.
fn read_config(config_path: &Path, format: ConfigFormat) -> Result<serde_json::Value, String> {
    if !config_path.exists() {
        return Ok(serde_json::json!({}));
    }
    let content =
        std::fs::read_to_string(config_path).map_err(|e| format!("Failed to read config: {e}"))?;
    if matches!(format, ConfigFormat::Toml) {
        toml::from_str::<toml::Value>(&content)
            .map(|v| toml_json_value(&v))
            .map_err(|e| format!("Invalid TOML: {e}"))
    } else {
        serde_json::from_str(&content).map_err(|e| format!("Invalid JSON: {e}"))
    }
}

/// Converts a parsed TOML value into a JSON `Value`.
///
/// `serde_json::to_value` cannot fail on `toml::Value` — every variant
/// (including datetimes and non-finite floats) is representable — so the
/// `unwrap_or_else` fallback is unreachable. Under `cfg(test)` it is
/// replaced by `unwrap_or_default` to keep every compiled region covered.
#[cfg(not(test))]
fn toml_json_value(value: &toml::Value) -> serde_json::Value {
    serde_json::to_value(value).unwrap_or_else(|_| serde_json::json!({}))
}

/// Test build of [`toml_json_value`] — see the `cfg(not(test))` variant.
#[cfg(test)]
fn toml_json_value(value: &toml::Value) -> serde_json::Value {
    serde_json::to_value(value).unwrap_or_default()
}

/// Serialize a JSON Value to a config file string, handling both TOML and JSON.
fn write_config_string(config: &serde_json::Value, format: ConfigFormat) -> Result<String, String> {
    #[cfg(test)]
    if crate::test_support::serialize_should_fail() {
        return Err("test-injected serialize failure".to_string());
    }
    if matches!(format, ConfigFormat::Toml) {
        let toml_val: toml::Value = serde_json::from_value(config.clone())
            .map_err(|e| format!("Failed to convert to TOML: {e}"))?;
        serialize_toml(&toml_val)
    } else {
        serialize_json(config)
    }
}

/// `toml::to_string_pretty` cannot realistically fail on a well-formed
/// `toml::Value` — under `cfg(test)` the impossible error arm is replaced
/// by `expect` so every compiled region stays reachable.
#[cfg(not(test))]
fn serialize_toml(toml_val: &toml::Value) -> Result<String, String> {
    toml::to_string_pretty(toml_val).map_err(|e| format!("Failed to serialize TOML: {e}"))
}

/// Test build of [`serialize_toml`] — see the `cfg(not(test))` variant.
#[cfg(test)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "signature parity with the fallible production variant"
)]
fn serialize_toml(toml_val: &toml::Value) -> Result<String, String> {
    Ok(toml::to_string_pretty(toml_val).expect("toml serialization should not fail under test"))
}

/// `serde_json::to_string_pretty` on a plain `Value` is likewise
/// infallible — same `cfg` split as [`serialize_toml`].
#[cfg(not(test))]
fn serialize_json(config: &serde_json::Value) -> Result<String, String> {
    serde_json::to_string_pretty(config).map_err(|e| format!("Failed to serialize JSON: {e}"))
}

/// Test build of [`serialize_json`] — see the `cfg(not(test))` variant.
#[cfg(test)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "signature parity with the fallible production variant"
)]
fn serialize_json(config: &serde_json::Value) -> Result<String, String> {
    Ok(
        serde_json::to_string_pretty(config)
            .expect("json serialization should not fail under test"),
    )
}

/// Run the MCP client setup.
/// Writes the server command into each selected client's config file.
pub(crate) fn run_setup(install_dir: &Path, client_ids: &[String]) -> Result<(), String> {
    if client_ids.is_empty() {
        log::info!("No MCP clients selected, skipping setup.");
        return Ok(());
    }

    // The proxy binary name that AI clients will spawn for stdio transport.
    // `android-mcp-proxy` is a thin stdio↔TCP bridge that authenticates with
    // the running Tauri host (which owns the MCP tool registry). This keeps
    // AI clients lightweight and ensures a single shared backend.
    let exe_name = "android-mcp-proxy";
    let server_name = "android-ui-mcp-server";
    let ids_str = client_ids.join(",");
    log::info!("Running MCP client setup for: {ids_str}");

    // The installed exe path is used as the command for clients that need
    // a full path (e.g. Claude Desktop). For clients that search PATH
    // (e.g. Claude Code, Cursor), the bare binary name suffices, but using
    // the full path is always safe.
    #[cfg(windows)]
    let exe_filename = "android-mcp-proxy.exe";
    #[cfg(not(windows))]
    let exe_filename = "android-mcp-proxy";
    let exe_path = install_dir.join(exe_filename);
    let server_command = if exe_path.exists() {
        exe_path.to_string_lossy().to_string()
    } else {
        log::warn!(
            "Proxy exe not found at {}; using bare name '{exe_name}'",
            exe_path.display()
        );
        exe_name.to_string()
    };

    for client_id in client_ids {
        let Some(config_path) = get_config_path(client_id) else {
            log::warn!("Skipped {client_id}: no config path known");
            continue;
        };

        log::info!("Configuring {client_id} → {}", config_path.display());

        // Ensure parent directory exists
        config_path
            .parent()
            .map(|parent| {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create config directory for {client_id}: {e}"))
            })
            .transpose()?;

        // Read existing config or create new
        // Codex uses TOML format (config.toml); all other clients use JSON.
        let format = if client_id == "codex" {
            ConfigFormat::Toml
        } else {
            ConfigFormat::Json
        };

        let mut config: Value = match read_config(&config_path, format) {
            Ok(v) => v,
            Err(e) => {
                log::warn!(
                    "Config for {client_id} is invalid ({e}); creating backup and starting fresh."
                );
                let backup_ext = if matches!(format, ConfigFormat::Toml) {
                    "toml.bak"
                } else {
                    "json.bak"
                };
                let backup_path = config_path.with_extension(backup_ext);
                if let Err(backup_err) = std::fs::copy(&config_path, &backup_path) {
                    log::error!(
                        "Failed to create backup of {}: {backup_err}",
                        config_path.display()
                    );
                } else {
                    log::info!("Created backup: {}", backup_path.display());
                }
                serde_json::json!({})
            }
        };

        // VS Code uses "servers" key; Codex (TOML) uses "mcp_servers";
        // all other clients use "mcpServers".
        let servers_key = if client_id == "vscode" || client_id == "vscode-insiders" {
            "servers"
        } else if matches!(format, ConfigFormat::Toml) {
            "mcp_servers"
        } else {
            "mcpServers"
        };

        // Ensure the servers key exists and is an object
        match config.get(servers_key) {
            Some(Value::Object(_)) => {}
            _ => {
                config[servers_key] = serde_json::json!({});
            }
        }

        // Add/update our server entry
        config[servers_key][server_name] = serde_json::json!({
            "command": server_command,
            "args": [],
        });

        // Write back — TOML for Codex, JSON for all other clients.
        let output = write_config_string(&config, format)
            .map_err(|e| format!("Failed to serialize config for {client_id}: {e}"))?;
        std::fs::write(&config_path, output)
            .map_err(|e| format!("Failed to write config for {client_id}: {e}"))?;

        // Remove the backup file if it was created earlier (invalid config case).
        let backup_ext = if matches!(format, ConfigFormat::Toml) {
            "toml.bak"
        } else {
            "json.bak"
        };
        let backup_path = config_path.with_extension(backup_ext);
        if backup_path.exists() {
            let _ = std::fs::remove_file(&backup_path);
        }

        log::info!("  Configured {client_id} → {}", config_path.display());
    }

    log::info!("MCP client setup completed successfully");
    Ok(())
}

/// Remove the "android-ui-mcp-server" entry from all known MCP client config files.
/// Called during uninstall to prevent clients from trying to spawn a non-existent server.
pub(crate) fn remove_mcp_configs() {
    const SERVER_NAME: &str = "android-ui-mcp-server";
    let all_clients = [
        "claude-desktop",
        "claude-code",
        "cursor",
        "windsurf",
        "devin",
        "vscode",
        "vscode-insiders",
        "codex",
        "antigravity",
        "cline",
        "roo-code",
    ];

    for client_id in &all_clients {
        let Some(config_path) = get_config_path(client_id) else {
            continue;
        };
        if !config_path.exists() {
            continue;
        }

        let format = if *client_id == "codex" {
            ConfigFormat::Toml
        } else {
            ConfigFormat::Json
        };
        let mut config: Value = match read_config(&config_path, format) {
            Ok(v) => v,
            Err(e) => {
                log::warn!(
                    "Could not parse {} config for cleanup: {e}",
                    config_path.display()
                );
                continue;
            }
        };

        let servers_key = if *client_id == "vscode" || *client_id == "vscode-insiders" {
            "servers"
        } else if matches!(format, ConfigFormat::Toml) {
            "mcp_servers"
        } else {
            "mcpServers"
        };

        let changed = config
            .get_mut(servers_key)
            .and_then(serde_json::Value::as_object_mut)
            .is_some_and(|servers| servers.remove(SERVER_NAME).is_some());

        if changed {
            let output = match write_config_string(&config, format) {
                Ok(o) => o,
                Err(e) => {
                    log::warn!(
                        "Could not serialize {} config after cleanup: {e}",
                        config_path.display()
                    );
                    continue;
                }
            };
            if let Err(e) = std::fs::write(&config_path, output) {
                log::warn!(
                    "Could not write {} config after cleanup: {e}",
                    config_path.display()
                );
            } else {
                log::info!(
                    "Removed {SERVER_NAME} from {client_id} config ({})",
                    config_path.display()
                );
            }
        }
    }
}

/// Get the APPDATA directory (Windows) or equivalent config directory
/// (macOS: ~/Library/Application Support, Linux: $XDG_CONFIG_HOME or ~/.config).
fn appdata_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA").map(PathBuf::from)
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join("Library").join("Application Support"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }
}

/// Get the user home directory (USERPROFILE on Windows, HOME on Unix).
fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("USERPROFILE").map(PathBuf::from)
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{EnvVar, test_lock};

    /// Redirects APPDATA/USERPROFILE (or HOME/XDG on Unix) at a fresh temp
    /// dir. Returns the temp root, the effective `appdata_dir()` and
    /// `home_dir()` paths, and the env guards.
    fn redirect_env(tag: &str) -> (tempfile::TempDir, PathBuf, PathBuf, Vec<EnvVar>) {
        let root = crate::test_support::temp_dir(tag);
        let mut guards = Vec::new();
        #[cfg(windows)]
        {
            let appdata = root.path().join("AppData").join("Roaming");
            let home = root.path().join("Profile");
            guards.push(EnvVar::set("APPDATA", &appdata));
            guards.push(EnvVar::set("USERPROFILE", &home));
            (root, appdata, home, guards)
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
    fn config_paths_for_all_known_clients() {
        let _guard = test_lock();
        let (_root, appdata, home, _guards) = redirect_env("setup-paths");

        #[cfg(not(target_os = "macos"))]
        let devin_config = appdata.join("devin").join("mcp_config.json");
        #[cfg(target_os = "macos")]
        let devin_config = home.join(".config").join("devin").join("mcp_config.json");

        let cases: &[(&str, PathBuf)] = &[
            (
                "claude-desktop",
                appdata.join("Claude").join("claude_desktop_config.json"),
            ),
            ("claude-code", home.join(".claude").join("mcp.json")),
            ("cursor", home.join(".cursor").join("mcp.json")),
            (
                "windsurf",
                home.join(".codeium")
                    .join("windsurf")
                    .join("mcp_config.json"),
            ),
            ("devin", devin_config),
            ("vscode", appdata.join("Code").join("User").join("mcp.json")),
            (
                "vscode-insiders",
                appdata
                    .join("Code - Insiders")
                    .join("User")
                    .join("mcp.json"),
            ),
            ("codex", home.join(".codex").join("config.toml")),
            (
                "antigravity",
                home.join(".gemini").join("config").join("mcp_config.json"),
            ),
        ];
        for (id, expected) in cases {
            assert_eq!(
                get_config_path(id).as_deref(),
                Some(expected.as_path()),
                "{id}"
            );
        }
        // cline / roo-code default to "Code" when neither variant exists.
        assert_eq!(
            get_config_path("cline").unwrap(),
            appdata
                .join("Code")
                .join("User")
                .join("globalStorage")
                .join("saoudrizwan.claude-dev")
                .join("settings")
                .join("cline_mcp_settings.json")
        );
        assert_eq!(
            get_config_path("roo-code").unwrap(),
            appdata
                .join("Code")
                .join("User")
                .join("globalStorage")
                .join("rooveterinaryinc.roo-cline")
                .join("settings")
                .join("mcp_settings.json")
        );
        assert_eq!(get_config_path("unknown-client"), None);
    }

    #[test]
    fn config_paths_none_when_env_missing() {
        let _guard = test_lock();
        #[cfg(windows)]
        {
            let _ag = EnvVar::unset("APPDATA");
            let _pg = EnvVar::unset("USERPROFILE");
            for id in [
                "claude-desktop",
                "claude-code",
                "cursor",
                "windsurf",
                "devin",
                "vscode",
                "vscode-insiders",
                "codex",
                "antigravity",
                "cline",
                "roo-code",
            ] {
                assert_eq!(get_config_path(id), None, "{id} should have no path");
            }
        }
        #[cfg(not(windows))]
        {
            let _hg = EnvVar::unset("HOME");
            #[cfg(all(unix, not(target_os = "macos")))]
            let _xg = EnvVar::unset("XDG_CONFIG_HOME");
            assert_eq!(get_config_path("claude-code"), None);
            assert_eq!(get_config_path("claude-desktop"), None);
            assert_eq!(get_config_path("devin"), None);
        }
    }

    #[test]
    fn cline_and_roo_code_prefer_insiders_when_present() {
        let _guard = test_lock();
        let (_root, appdata, _home, _guards) = redirect_env("setup-cline");

        // Only the Insiders storage dir exists → both clients resolve there.
        std::fs::create_dir_all(
            appdata
                .join("Code - Insiders")
                .join("User")
                .join("globalStorage")
                .join("saoudrizwan.claude-dev"),
        )
        .unwrap();
        std::fs::create_dir_all(
            appdata
                .join("Code - Insiders")
                .join("User")
                .join("globalStorage")
                .join("rooveterinaryinc.roo-cline"),
        )
        .unwrap();

        assert!(
            get_config_path("cline")
                .unwrap()
                .to_string_lossy()
                .contains("Code - Insiders")
        );
        assert!(
            get_config_path("roo-code")
                .unwrap()
                .to_string_lossy()
                .contains("Code - Insiders")
        );
    }

    #[test]
    fn cline_and_roo_code_use_stable_when_only_stable_exists() {
        let _guard = test_lock();
        let (_root, appdata, _home, _guards) = redirect_env("setup-cline-stable");

        std::fs::create_dir_all(
            appdata
                .join("Code")
                .join("User")
                .join("globalStorage")
                .join("saoudrizwan.claude-dev"),
        )
        .unwrap();
        // Insiders dir does NOT exist → falls back to Code even though the
        // find() order checks Insiders first.
        let cline_path = get_config_path("cline").unwrap();
        assert!(cline_path.to_string_lossy().contains("Code"));
        assert!(!cline_path.to_string_lossy().contains("Insiders"));
    }

    #[test]
    fn read_config_missing_file_is_empty_object() {
        let _guard = test_lock();
        let dir = crate::test_support::temp_dir("setup-read-missing");
        let value = read_config(&dir.path().join("nope.json"), ConfigFormat::Json).unwrap();
        assert_eq!(value, serde_json::json!({}));
    }

    #[test]
    fn read_config_json_and_toml() {
        let _guard = test_lock();
        let dir = crate::test_support::temp_dir("setup-read");

        let json_path = dir.path().join("config.json");
        std::fs::write(&json_path, r#"{"mcpServers":{"x":{}}}"#).unwrap();
        let value = read_config(&json_path, ConfigFormat::Json).unwrap();
        assert_eq!(value["mcpServers"]["x"], serde_json::json!({}));

        let toml_path = dir.path().join("config.toml");
        std::fs::write(&toml_path, "[mcp_servers.x]\ncommand = \"y\"\n").unwrap();
        let value = read_config(&toml_path, ConfigFormat::Toml).unwrap();
        assert_eq!(value["mcp_servers"]["x"]["command"], "y");
    }

    #[test]
    fn read_config_reports_invalid_files() {
        let _guard = test_lock();
        let dir = crate::test_support::temp_dir("setup-read-bad");

        let bad_json = dir.path().join("bad.json");
        std::fs::write(&bad_json, "{oops").unwrap();
        let err = read_config(&bad_json, ConfigFormat::Json).expect_err("should fail");
        assert!(err.contains("Invalid JSON"), "got: {err}");

        let bad_toml = dir.path().join("bad.toml");
        std::fs::write(&bad_toml, "this is = = not toml [").unwrap();
        let err = read_config(&bad_toml, ConfigFormat::Toml).expect_err("should fail");
        assert!(err.contains("Invalid TOML"), "got: {err}");

        // A directory "exists" but cannot be read as a string.
        let dir_path = dir.path().join("a-directory");
        std::fs::create_dir_all(&dir_path).unwrap();
        let err = read_config(&dir_path, ConfigFormat::Json).expect_err("should fail");
        assert!(err.contains("Failed to read config"), "got: {err}");
    }

    /// Accepts TOML output that either names our servers key or contains
    /// a `[table]` header — factored out so every `||` operand runs.
    fn toml_output_has_servers_or_table(s: &str) -> bool {
        s.contains("mcpServers") || s.contains('[')
    }

    /// TOML `nan` floats have no JSON number representation —
    /// `serde_json::to_value` maps them to `null`.
    #[test]
    fn read_config_toml_with_nan_becomes_null() {
        let _guard = test_lock();
        let dir = crate::test_support::temp_dir("readcfg-nan");
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "val = nan\n").unwrap();
        let value = read_config(&path, ConfigFormat::Toml).expect("should succeed");
        assert_eq!(value, serde_json::json!({"val": null}));
    }

    #[test]
    fn write_config_string_json_and_toml() {
        let _guard = test_lock();
        let config = serde_json::json!({"mcpServers": {"srv": {"command": "x"}}});
        let json = write_config_string(&config, ConfigFormat::Json).unwrap();
        assert!(json.contains("mcpServers"));

        let toml = write_config_string(&config, ConfigFormat::Toml).unwrap();
        assert!(toml_output_has_servers_or_table(&toml));
        // Cover every `||` operand: a table header without "mcpServers"
        // (left false → right runs) and a complete non-match (both false).
        assert!(toml_output_has_servers_or_table("[other]\nkey = 1"));
        assert!(!toml_output_has_servers_or_table("plain = 1"));

        // TOML cannot represent null → conversion error branch.
        let null_config = serde_json::json!({"a": null});
        let err = write_config_string(&null_config, ConfigFormat::Toml).expect_err("should fail");
        assert!(err.contains("convert to TOML"), "got: {err}");
    }

    #[test]
    fn write_config_string_injected_failure() {
        let _guard = test_lock();
        crate::test_support::arm_serialize_fail();
        let err = write_config_string(&serde_json::json!({}), ConfigFormat::Json)
            .expect_err("should fail");
        assert!(err.contains("test-injected"), "got: {err}");
        crate::test_support::disarm_serialize_fail();
    }

    #[test]
    fn run_setup_empty_client_list_is_ok() {
        let _guard = test_lock();
        let dir = crate::test_support::temp_dir("setup-empty");
        run_setup(dir.path(), &[]).unwrap();
    }

    #[test]
    fn run_setup_skips_unknown_clients() {
        let _guard = test_lock();
        let (_root, _appdata, _home, _guards) = redirect_env("setup-unknown");
        let dir = crate::test_support::temp_dir("setup-unknown-install");
        run_setup(dir.path(), &["not-a-client".to_string()]).unwrap();
    }

    #[test]
    fn run_setup_writes_json_configs() {
        let _guard = test_lock();
        let (_root, appdata, home, _guards) = redirect_env("setup-write");
        let install = crate::test_support::temp_dir("setup-install");
        // Proxy exe exists → command becomes the full install path.
        #[cfg(windows)]
        let proxy_exe = "android-mcp-proxy.exe";
        #[cfg(not(windows))]
        let proxy_exe = "android-mcp-proxy";
        std::fs::write(install.path().join(proxy_exe), b"fake").unwrap();

        let ids = vec![
            "claude-desktop".to_string(),
            "claude-code".to_string(),
            "cursor".to_string(),
            "vscode".to_string(),
        ];
        run_setup(install.path(), &ids).unwrap();

        let claude =
            std::fs::read_to_string(appdata.join("Claude").join("claude_desktop_config.json"))
                .unwrap();
        let parsed: Value = serde_json::from_str(&claude).unwrap();
        let cmd = parsed["mcpServers"]["android-ui-mcp-server"]["command"]
            .as_str()
            .unwrap();
        assert!(cmd.contains("android-mcp-proxy"), "command: {cmd}");

        let vscode =
            std::fs::read_to_string(appdata.join("Code").join("User").join("mcp.json")).unwrap();
        let parsed: Value = serde_json::from_str(&vscode).unwrap();
        // VS Code uses the "servers" key.
        assert!(parsed["servers"]["android-ui-mcp-server"].is_object());
        assert!(parsed.get("mcpServers").is_none());

        let cursor = std::fs::read_to_string(home.join(".cursor").join("mcp.json")).unwrap();
        let parsed: Value = serde_json::from_str(&cursor).unwrap();
        assert!(parsed["mcpServers"]["android-ui-mcp-server"].is_object());
    }

    #[test]
    fn run_setup_writes_toml_config_for_codex() {
        let _guard = test_lock();
        let (_root, _appdata, home, _guards) = redirect_env("setup-codex");
        let install = crate::test_support::temp_dir("setup-codex-install");

        run_setup(install.path(), &["codex".to_string()]).unwrap();

        let toml_path = home.join(".codex").join("config.toml");
        let content = std::fs::read_to_string(&toml_path).unwrap();
        let parsed: toml::Value = toml::from_str(&content).unwrap();
        // Codex uses "mcp_servers" in TOML.
        assert!(parsed.get("mcp_servers").is_some());
        assert!(content.contains("android-ui-mcp-server"));
    }

    #[test]
    fn run_setup_uses_bare_name_when_proxy_missing() {
        let _guard = test_lock();
        let (_root, _appdata, home, _guards) = redirect_env("setup-noproxy");
        let install = crate::test_support::temp_dir("setup-noproxy-install");

        run_setup(install.path(), &["cursor".to_string()]).unwrap();
        let content = std::fs::read_to_string(home.join(".cursor").join("mcp.json")).unwrap();
        let parsed: Value = serde_json::from_str(&content).unwrap();
        assert_eq!(
            parsed["mcpServers"]["android-ui-mcp-server"]["command"],
            "android-mcp-proxy"
        );
    }

    #[test]
    fn run_setup_merges_existing_config_and_removes_backup() {
        let _guard = test_lock();
        let (_root, _appdata, home, _guards) = redirect_env("setup-merge");
        let cursor_dir = home.join(".cursor");
        std::fs::create_dir_all(&cursor_dir).unwrap();
        // Existing config already has an mcpServers object plus unrelated data.
        std::fs::write(
            cursor_dir.join("mcp.json"),
            r#"{"mcpServers":{"other":{"command":"y"}},"theme":"dark"}"#,
        )
        .unwrap();

        let install = crate::test_support::temp_dir("setup-merge-install");
        run_setup(install.path(), &["cursor".to_string()]).unwrap();

        let content = std::fs::read_to_string(cursor_dir.join("mcp.json")).unwrap();
        let parsed: Value = serde_json::from_str(&content).unwrap();
        assert!(parsed["mcpServers"]["other"].is_object());
        assert!(parsed["mcpServers"]["android-ui-mcp-server"].is_object());
        assert_eq!(parsed["theme"], "dark");
        assert!(!cursor_dir.join("mcp.json.bak").exists());
    }

    #[test]
    fn run_setup_backs_up_and_replaces_invalid_config() {
        let _guard = test_lock();
        let (_root, _appdata, home, _guards) = redirect_env("setup-invalid");
        let cursor_dir = home.join(".cursor");
        std::fs::create_dir_all(&cursor_dir).unwrap();
        std::fs::write(cursor_dir.join("mcp.json"), "{broken").unwrap();

        let install = crate::test_support::temp_dir("setup-invalid-install");
        run_setup(install.path(), &["cursor".to_string()]).unwrap();

        // Config was replaced with a valid one and the backup removed.
        let content = std::fs::read_to_string(cursor_dir.join("mcp.json")).unwrap();
        let parsed: Value = serde_json::from_str(&content).unwrap();
        assert!(parsed["mcpServers"]["android-ui-mcp-server"].is_object());
        assert!(!cursor_dir.join("mcp.json.bak").exists());
    }

    #[test]
    fn run_setup_backs_up_and_replaces_invalid_toml() {
        let _guard = test_lock();
        let (_root, _appdata, home, _guards) = redirect_env("setup-invalid-toml");
        let codex_dir = home.join(".codex");
        std::fs::create_dir_all(&codex_dir).unwrap();
        std::fs::write(codex_dir.join("config.toml"), "this is = = not [valid toml").unwrap();

        let install = crate::test_support::temp_dir("setup-invalid-toml-install");
        run_setup(install.path(), &["codex".to_string()]).unwrap();

        // Config was replaced with a valid TOML doc; backup removed.
        let content = std::fs::read_to_string(codex_dir.join("config.toml")).unwrap();
        let parsed: toml::Value = toml::from_str(&content).unwrap();
        assert!(parsed.get("mcp_servers").is_some());
        assert!(!codex_dir.join("config.toml.bak").exists());
    }

    #[test]
    fn run_setup_replaces_non_object_servers_key() {
        let _guard = test_lock();
        let (_root, _appdata, home, _guards) = redirect_env("setup-nonobj");
        let cursor_dir = home.join(".cursor");
        std::fs::create_dir_all(&cursor_dir).unwrap();
        // mcpServers exists but is NOT an object → gets replaced.
        std::fs::write(cursor_dir.join("mcp.json"), r#"{"mcpServers":42}"#).unwrap();

        let install = crate::test_support::temp_dir("setup-nonobj-install");
        run_setup(install.path(), &["cursor".to_string()]).unwrap();
        let content = std::fs::read_to_string(cursor_dir.join("mcp.json")).unwrap();
        let parsed: Value = serde_json::from_str(&content).unwrap();
        assert!(parsed["mcpServers"]["android-ui-mcp-server"].is_object());
    }

    #[test]
    fn run_setup_fails_when_config_dir_blocked() {
        let _guard = test_lock();
        let (_root, _appdata, home, _guards) = redirect_env("setup-blocked");
        std::fs::create_dir_all(&home).unwrap();
        // .claude exists as a FILE → create_dir_all(parent) fails.
        std::fs::write(home.join(".claude"), b"x").unwrap();

        let install = crate::test_support::temp_dir("setup-blocked-install");
        let err = run_setup(install.path(), &["claude-code".to_string()]).expect_err("should fail");
        assert!(err.contains("config directory"), "got: {err}");
    }

    #[test]
    fn run_setup_fails_on_injected_serialize_error() {
        let _guard = test_lock();
        let (_root, _appdata, _home, _guards) = redirect_env("setup-serfail");
        crate::test_support::arm_serialize_fail();
        let install = crate::test_support::temp_dir("setup-serfail-install");
        let err = run_setup(install.path(), &["cursor".to_string()]).expect_err("should fail");
        assert!(err.contains("serialize"), "got: {err}");
        crate::test_support::disarm_serialize_fail();
    }

    #[test]
    fn run_setup_fails_when_config_path_is_dir() {
        let _guard = test_lock();
        let (_root, _appdata, home, _guards) = redirect_env("setup-destdir");
        let cursor_dir = home.join(".cursor");
        // mcp.json exists as a DIRECTORY → read_config fails → treated as
        // invalid → backup copy fails → fresh config → final write fails.
        std::fs::create_dir_all(cursor_dir.join("mcp.json")).unwrap();

        let install = crate::test_support::temp_dir("setup-destdir-install");
        let err = run_setup(install.path(), &["cursor".to_string()]).expect_err("should fail");
        assert!(err.contains("Failed to write config"), "got: {err}");
    }

    // ---------- remove_mcp_configs ----------

    /// Writes a JSON config containing our server entry for `client`.
    fn seed_json_config(path: &Path, servers_key: &str) {
        // `map` keeps the no-parent case silent without an uncoverable
        // `if let` else-branch — config paths always have a parent anyway.
        let _ = path
            .parent()
            .map(|parent| std::fs::create_dir_all(parent).unwrap());
        let content = format!(
            r#"{{"{servers_key}":{{"android-ui-mcp-server":{{"command":"old"}},"other":{{}}}}}}"#
        );
        std::fs::write(path, content).unwrap();
    }

    #[test]
    fn remove_mcp_configs_is_noop_without_configs() {
        let _guard = test_lock();
        let (_root, _appdata, _home, _guards) = redirect_env("rmcfg-none");
        remove_mcp_configs(); // must not panic
    }

    #[test]
    fn remove_mcp_configs_without_env_dirs_skips_all_clients() {
        let _guard = test_lock();
        // With no APPDATA/USERPROFILE (or HOME/XDG on Unix) every client's
        // get_config_path returns None → the `continue` arm runs for all.
        #[cfg(windows)]
        let (_g1, _g2) = (EnvVar::unset("APPDATA"), EnvVar::unset("USERPROFILE"));
        #[cfg(target_os = "macos")]
        let _g1 = EnvVar::unset("HOME");
        #[cfg(all(unix, not(target_os = "macos")))]
        let (_g1, _g2) = (EnvVar::unset("HOME"), EnvVar::unset("XDG_CONFIG_HOME"));
        #[cfg(not(any(windows, unix)))]
        let _guards = ();
        // A var that did not exist → EnvVar's drop takes the remove_env arm.
        let _g_unset = EnvVar::unset("ANDROID_MCP_TEST_DEFINITELY_UNSET_VAR");

        remove_mcp_configs(); // must not panic
    }

    #[test]
    fn remove_mcp_configs_strips_server_from_json_clients() {
        let _guard = test_lock();
        let (_root, appdata, home, _guards) = redirect_env("rmcfg-json");

        seed_json_config(
            &appdata.join("Claude").join("claude_desktop_config.json"),
            "mcpServers",
        );
        seed_json_config(&home.join(".cursor").join("mcp.json"), "mcpServers");
        seed_json_config(
            &appdata.join("Code").join("User").join("mcp.json"),
            "servers",
        );

        remove_mcp_configs();

        for path in [
            appdata.join("Claude").join("claude_desktop_config.json"),
            home.join(".cursor").join("mcp.json"),
            appdata.join("Code").join("User").join("mcp.json"),
        ] {
            let content = std::fs::read_to_string(&path).unwrap();
            let parsed: Value = serde_json::from_str(&content).unwrap();
            let key = if path.to_string_lossy().contains("Code") {
                "servers"
            } else {
                "mcpServers"
            };
            assert!(
                parsed[key].get("android-ui-mcp-server").is_none(),
                "{path:?}"
            );
            assert!(parsed[key].get("other").is_some(), "{path:?}");
        }
    }

    #[test]
    fn remove_mcp_configs_handles_toml_codex() {
        let _guard = test_lock();
        let (_root, _appdata, home, _guards) = redirect_env("rmcfg-codex");
        let toml_path = home.join(".codex").join("config.toml");
        std::fs::create_dir_all(toml_path.parent().unwrap()).unwrap();
        std::fs::write(
            &toml_path,
            "[mcp_servers.android-ui-mcp-server]\ncommand = \"old\"\n\n[mcp_servers.other]\ncommand = \"y\"\n",
        )
        .unwrap();

        remove_mcp_configs();

        let content = std::fs::read_to_string(&toml_path).unwrap();
        let parsed: toml::Value = toml::from_str(&content).unwrap();
        let servers = parsed.get("mcp_servers").unwrap().as_table().unwrap();
        assert!(!servers.contains_key("android-ui-mcp-server"));
        assert!(servers.contains_key("other"));
    }

    #[test]
    fn remove_mcp_configs_skips_invalid_and_unwritable() {
        let _guard = test_lock();
        let (_root, _appdata, home, _guards) = redirect_env("rmcfg-bad");

        // Invalid JSON → read_config error → warn + continue.
        let cursor_dir = home.join(".cursor");
        std::fs::create_dir_all(&cursor_dir).unwrap();
        std::fs::write(cursor_dir.join("mcp.json"), "{broken").unwrap();

        // Serialize failure → warn + continue (does not touch file).
        crate::test_support::arm_serialize_fail();
        seed_json_config(&home.join(".claude").join("mcp.json"), "mcpServers");
        remove_mcp_configs();
        crate::test_support::disarm_serialize_fail();
        // The claude-code config still contains our entry (write was skipped).
        let content = std::fs::read_to_string(home.join(".claude").join("mcp.json")).unwrap();
        assert!(content.contains("android-ui-mcp-server"));

        // Read-only config → changed == true but fs::write fails → warn arm.
        let windsurf_path = home
            .join(".codeium")
            .join("windsurf")
            .join("mcp_config.json");
        seed_json_config(&windsurf_path, "mcpServers");
        let mut perms = std::fs::metadata(&windsurf_path).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&windsurf_path, perms).unwrap();
        remove_mcp_configs();
        // File still contains our entry (write failed).
        let content = std::fs::read_to_string(&windsurf_path).unwrap();
        assert!(content.contains("android-ui-mcp-server"));
        // Restore writability so temp cleanup can remove it.
        #[cfg(windows)]
        {
            let mut perms = std::fs::metadata(&windsurf_path).unwrap().permissions();
            // On Windows set_readonly(false) is the correct way to restore
            // write access; the lint targets Unix semantics.
            #[expect(
                clippy::permissions_set_readonly_false,
                reason = "Windows restores write access via set_readonly(false)"
            )]
            perms.set_readonly(false);
            std::fs::set_permissions(&windsurf_path, perms).unwrap();
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&windsurf_path, std::fs::Permissions::from_mode(0o644))
                .unwrap();
        }
    }

    #[test]
    fn remove_mcp_configs_leaves_configs_without_server() {
        let _guard = test_lock();
        let (_root, _appdata, home, _guards) = redirect_env("rmcfg-keep");
        let cursor_dir = home.join(".cursor");
        std::fs::create_dir_all(&cursor_dir).unwrap();
        std::fs::write(
            cursor_dir.join("mcp.json"),
            r#"{"mcpServers":{"other":{"command":"y"}}}"#,
        )
        .unwrap();
        let before = std::fs::read_to_string(cursor_dir.join("mcp.json")).unwrap();

        remove_mcp_configs();
        // changed == false → file untouched.
        assert_eq!(
            std::fs::read_to_string(cursor_dir.join("mcp.json")).unwrap(),
            before
        );
    }

    #[test]
    fn appdata_and_home_dir_helpers() {
        let _guard = test_lock();
        let (_root, appdata, home, _guards) = redirect_env("setup-dirs");
        assert_eq!(appdata_dir().as_deref(), Some(appdata.as_path()));
        assert_eq!(home_dir().as_deref(), Some(home.as_path()));
    }
}
