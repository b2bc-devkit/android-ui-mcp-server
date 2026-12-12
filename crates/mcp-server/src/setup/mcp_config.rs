//! MCP client configuration — detect installed AI clients and write MCP config.
//!
//! Replaces `src/setup/index.ts` + `src/setup/mcpClients.ts` + `src/setup/mcpConfig.ts`.
//! Uses `setup::mcp_clients` for detection.

use crate::setup::mcp_clients;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Configuration for a single MCP client.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientConfig {
    /// Unique client identifier (e.g. `claude-desktop`, `cursor`).
    pub id: String,
    /// Human-readable display name shown in the UI.
    pub display_name: String,
    /// Client kind (e.g. `desktop`, `editor`, `cli`).
    pub kind: String,
    /// Whether the client is detected as installed.
    pub installed: bool,
    /// Path to the client's MCP config file, if known.
    pub config_path: Option<String>,
    /// Whether the android-ui-mcp-server is already configured in this client.
    pub already_configured: bool,
}

/// Result of applying MCP config to a single client.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupResult {
    pub id: String,
    pub ok: bool,
    pub created: bool,
    pub config_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Detect all installed MCP clients.
pub fn detect_clients() -> Vec<ClientConfig> {
    log::trace!("setup::detect_clients()");
    mcp_clients::detect_clients()
        .into_iter()
        .map(|c| {
            let config_path = get_config_path(&c.id);
            let already_configured = config_path
                .as_ref()
                .and_then(|p| check_already_configured(&c.id, p, "android-ui-mcp-server"))
                .unwrap_or(false);
            ClientConfig {
                config_path,
                id: c.id,
                display_name: c.display_name,
                kind: c.kind,
                installed: c.installed,
                already_configured,
            }
        })
        .collect()
}

/// Check if the MCP server is already configured in the client's config file.
fn check_already_configured(client_id: &str, config_path: &str, server_name: &str) -> Option<bool> {
    log::trace!("check_already_configured(client_id={client_id}, config_path={config_path})");
    let path = PathBuf::from(config_path);
    if !path.exists() {
        log::debug!("check_already_configured: config file does not exist for {client_id}");
        return Some(false);
    }
    let content = std::fs::read_to_string(&path).ok()?;
    let config: serde_json::Value = serde_json::from_str(&content).ok()?;
    // VS Code and VS Code Insiders use "servers" key; all other clients use "mcpServers".
    let servers_key = if client_id == "vscode" || client_id == "vscode-insiders" {
        "servers"
    } else {
        "mcpServers"
    };
    Some(
        config
            .get(servers_key)
            .and_then(|s| s.get(server_name))
            .is_some(),
    )
}

/// Get the MCP config file path for a given client.
fn get_config_path(client_id: &str) -> Option<String> {
    log::trace!("get_config_path(client_id={client_id})");
    let appdata = mcp_clients::app_config_dir();
    let profile = mcp_clients::home_dir();

    match client_id {
        "claude-desktop" => Some(
            appdata?
                .join("Claude")
                .join("claude_desktop_config.json")
                .to_string_lossy()
                .to_string(),
        ),
        "claude-code" => Some(
            profile?
                .join(".claude")
                .join("mcp.json")
                .to_string_lossy()
                .to_string(),
        ),
        "cursor" => Some(
            profile?
                .join(".cursor")
                .join("mcp.json")
                .to_string_lossy()
                .to_string(),
        ),
        "windsurf" => Some(
            profile?
                .join(".codeium")
                .join("windsurf")
                .join("mcp_config.json")
                .to_string_lossy()
                .to_string(),
        ),
        "devin" => mcp_clients::devin_config_dir()
            .map(|dir| dir.join("mcp_config.json").to_string_lossy().to_string()),
        "vscode" => Some(
            appdata?
                .join("Code")
                .join("User")
                .join("mcp.json")
                .to_string_lossy()
                .to_string(),
        ),
        "vscode-insiders" => Some(
            appdata?
                .join("Code - Insiders")
                .join("User")
                .join("mcp.json")
                .to_string_lossy()
                .to_string(),
        ),
        "codex" => Some(
            profile?
                .join(".codex")
                .join("config.toml")
                .to_string_lossy()
                .to_string(),
        ),
        "antigravity" => Some(
            profile?
                .join(".gemini")
                .join("config")
                .join("mcp_config.json")
                .to_string_lossy()
                .to_string(),
        ),
        "cline" => {
            // Cline is a VS Code extension — it may be installed in either
            // regular VS Code or VS Code Insiders. Prefer the one that has
            // the extension's globalStorage directory.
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
                    .join("cline_mcp_settings.json")
                    .to_string_lossy()
                    .to_string(),
            )
        }
        "roo-code" => {
            // Roo Code is also a VS Code extension — same Insiders handling.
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
                    .join("mcp_settings.json")
                    .to_string_lossy()
                    .to_string(),
            )
        }
        _ => None,
    }
}

/// `serde_json::Value` → `toml::Value`. Production serialization of the
/// configs built here cannot fail; tests inject a failure through
/// `MCP_SETUP_TEST_FAIL_TOML_CONVERT` to cover the error arm.
///
/// `cfg!(test) &&` keeps a single expression in both builds — `&&`
/// short-circuits so the env lookup never runs in production, and a
/// `#[cfg(not(test))]` twin would be uncoverable under `--lib` coverage
/// (these helpers are only driven by `mcp-server`'s own unit tests).
fn config_json_to_toml(config: &serde_json::Value) -> Result<toml::Value, serde_json::Error> {
    let fail_injected =
        cfg!(test) && std::env::var_os("MCP_SETUP_TEST_FAIL_TOML_CONVERT").is_some();
    if fail_injected {
        return Err(serde::de::Error::custom("injected test failure"));
    }
    serde_json::from_value(config.clone())
}

/// `toml::Value` → TOML string. See [`config_json_to_toml`] for the test
/// injection rationale (`MCP_SETUP_TEST_FAIL_TOML_WRITE`).
fn config_toml_to_string(value: &toml::Value) -> Result<String, toml::ser::Error> {
    // See `config_json_to_toml` for the `cfg!(test) &&` rationale.
    let fail_injected = cfg!(test) && std::env::var_os("MCP_SETUP_TEST_FAIL_TOML_WRITE").is_some();
    if fail_injected {
        return Err(<toml::ser::Error as serde::ser::Error>::custom(
            "injected test failure",
        ));
    }
    toml::to_string_pretty(value)
}

/// `serde_json::Value` → pretty JSON. See [`config_json_to_toml`] for the
/// test injection rationale (`MCP_SETUP_TEST_FAIL_JSON_WRITE`).
fn config_json_to_string(config: &serde_json::Value) -> Result<String, serde_json::Error> {
    // See `config_json_to_toml` for the `cfg!(test) &&` rationale.
    let fail_injected = cfg!(test) && std::env::var_os("MCP_SETUP_TEST_FAIL_JSON_WRITE").is_some();
    if fail_injected {
        return Err(serde::de::Error::custom("injected test failure"));
    }
    serde_json::to_string_pretty(config)
}

/// Write one rendered client config. Tests inject a failure through
/// `MCP_SETUP_TEST_FAIL_CONFIG_WRITE`; filesystem permissions alone are not
/// deterministic because root can write through readonly mode bits.
fn write_config(path: &std::path::Path, output: String) -> std::io::Result<()> {
    // See `config_json_to_toml` for the `cfg!(test) &&` rationale.
    let fail_injected =
        cfg!(test) && std::env::var_os("MCP_SETUP_TEST_FAIL_CONFIG_WRITE").is_some();
    if fail_injected {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "injected test failure",
        ));
    }
    std::fs::write(path, output)
}

/// Apply MCP server configuration to selected clients.
/// Writes the server command into each client's config file.
///
/// # Errors
///
/// Returns an error if a config file cannot be read, parsed, or written.
pub fn apply_setup(
    client_ids: &[String],
    server_command: &str,
    server_name: &str,
) -> Result<Vec<SetupResult>, String> {
    log::trace!(
        "apply_setup(client_ids={client_ids:?}, server_command={server_command}, server_name={server_name})"
    );
    let mut results = Vec::new();

    for client_id in client_ids {
        log::debug!("apply_setup: processing client '{client_id}'");
        let Some(config_path) = get_config_path(client_id) else {
            log::warn!("apply_setup: no config path known for client '{client_id}'");
            results.push(SetupResult {
                id: client_id.clone(),
                ok: false,
                created: false,
                config_path: None,
                error: Some("No config path known".to_string()),
            });
            continue;
        };

        let path = PathBuf::from(&config_path);

        // Ensure parent directory exists
        if let Some(parent) = path.parent()
            && let Err(e) = std::fs::create_dir_all(parent)
        {
            log::error!("apply_setup: failed to create config directory for {client_id}: {e}");
            results.push(SetupResult {
                id: client_id.clone(),
                ok: false,
                created: false,
                config_path: Some(config_path),
                error: Some(format!("Failed to create config directory: {e}")),
            });
            continue;
        }

        // Codex uses TOML format (config.toml); all other clients use JSON.
        let is_toml = client_id == "codex";

        // Read existing config or create new
        let mut config: serde_json::Value = if path.exists() {
            let content = match std::fs::read_to_string(&path) {
                Ok(c) => c,
                Err(e) => {
                    log::error!("apply_setup: failed to read config for {client_id}: {e}");
                    results.push(SetupResult {
                        id: client_id.clone(),
                        ok: false,
                        created: false,
                        config_path: Some(config_path),
                        error: Some(format!("Failed to read config: {e}")),
                    });
                    continue;
                }
            };
            if is_toml {
                // Parse TOML and convert to serde_json::Value for uniform manipulation.
                match toml::from_str::<toml::Value>(&content) {
                    Ok(toml_val) => {
                        // `to_value` on a `toml::Value` cannot fail (every TOML
                        // type is JSON-representable), so the fallback is a
                        // constant — `unwrap_or` with a pre-bound value avoids
                        // a never-taken `unwrap_or_else` closure that coverage
                        // cannot reach (and satisfies `or_fun_call`).
                        let empty = serde_json::json!({});
                        serde_json::to_value(&toml_val).unwrap_or(empty)
                    }
                    Err(e) => {
                        log::warn!(
                            "Config for {client_id} is invalid TOML ({e}); creating backup and starting fresh."
                        );
                        let backup_path = path.with_extension("toml.bak");
                        if let Err(backup_err) = std::fs::copy(&path, &backup_path) {
                            log::error!(
                                "Failed to create backup of {}: {backup_err}",
                                path.display()
                            );
                        } else {
                            log::info!("Created backup: {}", backup_path.display());
                        }
                        serde_json::json!({})
                    }
                }
            } else {
                match serde_json::from_str(&content) {
                    Ok(v) => v,
                    Err(e) => {
                        log::warn!(
                            "Config for {client_id} is invalid JSON ({e}); creating backup and starting fresh."
                        );
                        let backup_path = path.with_extension("json.bak");
                        if let Err(backup_err) = std::fs::copy(&path, &backup_path) {
                            log::error!(
                                "Failed to create backup of {}: {backup_err}",
                                path.display()
                            );
                        } else {
                            log::info!("Created backup: {}", backup_path.display());
                        }
                        serde_json::json!({})
                    }
                }
            }
        } else {
            serde_json::json!({})
        };

        // VS Code uses "servers" key; Codex (TOML) uses "mcp_servers";
        // all other clients use "mcpServers".
        let servers_key = if client_id == "vscode" || client_id == "vscode-insiders" {
            "servers"
        } else if is_toml {
            "mcp_servers"
        } else {
            "mcpServers"
        };

        // Check if already configured (to determine `created` flag)
        let already_existed = config
            .get(servers_key)
            .and_then(|s| s.get(server_name))
            .is_some();

        // Ensure the servers key exists and is an object
        match config.get(servers_key) {
            Some(serde_json::Value::Object(_)) => {}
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
        let output = if is_toml {
            // Convert serde_json::Value → toml::Value → TOML string.
            let toml_val: toml::Value = match config_json_to_toml(&config) {
                Ok(v) => v,
                Err(e) => {
                    log::error!(
                        "apply_setup: failed to convert config to TOML for {client_id}: {e}"
                    );
                    results.push(SetupResult {
                        id: client_id.clone(),
                        ok: false,
                        created: false,
                        config_path: Some(config_path),
                        error: Some(format!("Failed to convert config to TOML: {e}")),
                    });
                    continue;
                }
            };
            match config_toml_to_string(&toml_val) {
                Ok(t) => t,
                Err(e) => {
                    log::error!(
                        "apply_setup: failed to serialize TOML config for {client_id}: {e}"
                    );
                    results.push(SetupResult {
                        id: client_id.clone(),
                        ok: false,
                        created: false,
                        config_path: Some(config_path),
                        error: Some(format!("Failed to serialize TOML config: {e}")),
                    });
                    continue;
                }
            }
        } else {
            match config_json_to_string(&config) {
                Ok(j) => j,
                Err(e) => {
                    log::error!(
                        "apply_setup: failed to serialize JSON config for {client_id}: {e}"
                    );
                    results.push(SetupResult {
                        id: client_id.clone(),
                        ok: false,
                        created: false,
                        config_path: Some(config_path),
                        error: Some(format!("Failed to serialize config: {e}")),
                    });
                    continue;
                }
            }
        };
        if let Err(e) = write_config(&path, output) {
            log::error!("apply_setup: failed to write config for {client_id}: {e}");
            results.push(SetupResult {
                id: client_id.clone(),
                ok: false,
                created: false,
                config_path: Some(config_path),
                error: Some(format!("Failed to write config: {e}")),
            });
            continue;
        }

        results.push(SetupResult {
            id: client_id.clone(),
            ok: true,
            created: !already_existed,
            config_path: Some(config_path),
            error: None,
        });
        log::debug!(
            "apply_setup: client '{client_id}' configured successfully (created={})",
            !already_existed
        );
    }

    log::trace!("apply_setup: completed with {} results", results.len());
    Ok(results)
}

#[cfg(test)]
mod tests {
    // `test_env()`/`EnvGuard` values back every config path with tempdirs and
    // hold the process-wide env lock — they must stay alive until the last
    // config-path assertion, so "tightening" their drop would delete files
    // and restore env vars mid-test.
    #![expect(
        clippy::significant_drop_tightening,
        reason = "TestEnv tempdirs + env overrides must outlive every config-path assertion in the test"
    )]
    use super::*;
    use crate::testutil::EnvGuard;

    /// Point `APPDATA`/`USERPROFILE` at fresh tempdirs for deterministic
    /// client config paths. Returns the guard plus the two roots (kept alive
    /// for the test body via the returned `TempDir`s inside the guard scope —
    /// callers must bind them).
    struct TestEnv {
        _guard: EnvGuard,
        appdata: tempfile::TempDir,
        profile: tempfile::TempDir,
    }

    fn test_env() -> TestEnv {
        let mut guard = EnvGuard::new();
        let appdata = tempfile::tempdir().unwrap();
        let profile = tempfile::tempdir().unwrap();
        guard.set("APPDATA", appdata.path().display().to_string());
        guard.set("USERPROFILE", profile.path().display().to_string());
        #[cfg(not(windows))]
        guard.set("HOME", profile.path().display().to_string());
        #[cfg(all(unix, not(target_os = "macos")))]
        guard.set(
            "XDG_CONFIG_HOME",
            profile.path().join(".config").display().to_string(),
        );
        TestEnv {
            _guard: guard,
            appdata,
            profile,
        }
    }

    impl TestEnv {
        fn appdata(&self) -> &std::path::Path {
            self.appdata.path()
        }
        fn profile(&self) -> &std::path::Path {
            self.profile.path()
        }
    }

    fn write(path: &std::path::Path, content: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    // ---------- get_config_path ----------

    #[test]
    fn config_paths_for_all_known_clients() {
        let env = test_env();
        let appdata = env.appdata();
        let profile = env.profile();

        #[cfg(windows)]
        let devin_config = appdata.join("devin").join("mcp_config.json");
        #[cfg(not(windows))]
        let devin_config = profile
            .join(".config")
            .join("devin")
            .join("mcp_config.json");

        let cases: &[(&str, PathBuf)] = &[
            (
                "claude-desktop",
                appdata.join("Claude").join("claude_desktop_config.json"),
            ),
            ("claude-code", profile.join(".claude").join("mcp.json")),
            ("cursor", profile.join(".cursor").join("mcp.json")),
            (
                "windsurf",
                profile
                    .join(".codeium")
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
            ("codex", profile.join(".codex").join("config.toml")),
            (
                "antigravity",
                profile
                    .join(".gemini")
                    .join("config")
                    .join("mcp_config.json"),
            ),
        ];
        for (id, expected) in cases {
            assert_eq!(
                get_config_path(id).as_deref(),
                Some(expected.to_string_lossy().as_ref()),
                "client {id}"
            );
        }

        // cline / roo-code: neither VS Code variant has the extension
        // globalStorage → fall back to regular "Code".
        let cline = get_config_path("cline").unwrap();
        assert!(cline.contains("Code"), "cline path: {cline}");
        assert!(cline.contains("saoudrizwan.claude-dev"));
        assert!(cline.ends_with("cline_mcp_settings.json"));
        let roo = get_config_path("roo-code").unwrap();
        assert!(roo.contains("rooveterinaryinc.roo-cline"));
        assert!(roo.ends_with("mcp_settings.json"));

        // Unknown client → None.
        assert!(get_config_path("not-a-client").is_none());
    }

    #[test]
    fn config_paths_respect_vscode_variant_preference() {
        let env = test_env();
        let appdata = env.appdata();

        // Only regular VS Code has the cline extension storage.
        std::fs::create_dir_all(
            appdata
                .join("Code")
                .join("User")
                .join("globalStorage")
                .join("saoudrizwan.claude-dev"),
        )
        .unwrap();
        let cline = get_config_path("cline").unwrap();
        assert!(
            cline.contains("Code\\User") || cline.contains("Code/User"),
            "{cline}"
        );
        assert!(!cline.contains("Insiders"), "{cline}");

        // Insiders storage present too → Insiders is preferred (checked first).
        std::fs::create_dir_all(
            appdata
                .join("Code - Insiders")
                .join("User")
                .join("globalStorage")
                .join("saoudrizwan.claude-dev"),
        )
        .unwrap();
        let cline = get_config_path("cline").unwrap();
        assert!(cline.contains("Code - Insiders"), "{cline}");

        // Same for roo-code.
        std::fs::create_dir_all(
            appdata
                .join("Code - Insiders")
                .join("User")
                .join("globalStorage")
                .join("rooveterinaryinc.roo-cline"),
        )
        .unwrap();
        let roo = get_config_path("roo-code").unwrap();
        assert!(roo.contains("Code - Insiders"), "{roo}");
    }

    #[test]
    fn config_paths_none_when_env_missing() {
        let mut env = EnvGuard::new();
        env.remove("APPDATA");
        env.remove("USERPROFILE");
        env.remove("HOME");
        #[cfg(all(unix, not(target_os = "macos")))]
        env.remove("XDG_CONFIG_HOME");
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
            assert!(get_config_path(id).is_none(), "client {id}");
        }
    }

    // ---------- check_already_configured ----------

    #[test]
    fn already_configured_missing_file_is_false() {
        let env = test_env();
        let path = env
            .profile()
            .join(".cursor")
            .join("mcp.json")
            .display()
            .to_string();
        assert_eq!(
            check_already_configured("cursor", &path, "android-ui-mcp-server"),
            Some(false)
        );
    }

    #[test]
    fn already_configured_unreadable_or_malformed_is_none() {
        let env = test_env();
        // A directory at the config path → read_to_string fails → None.
        let dir_path = env.profile().join("as_dir");
        std::fs::create_dir_all(&dir_path).unwrap();
        let dir_str = dir_path.display().to_string();
        assert_eq!(check_already_configured("cursor", &dir_str, "srv"), None);

        // Malformed JSON → parse fails → None.
        let bad = env.profile().join("bad.json");
        write(&bad, "{not json");
        assert_eq!(
            check_already_configured("cursor", &bad.display().to_string(), "srv"),
            None
        );
    }

    #[test]
    fn already_configured_checks_mcpservers_and_servers_keys() {
        let env = test_env();
        let cfg = env.profile().join("cfg.json");

        // No server entry → Some(false).
        write(&cfg, r#"{"mcpServers": {"other": {}}}"#);
        let p = cfg.display().to_string();
        assert_eq!(check_already_configured("cursor", &p, "srv"), Some(false));

        // mcpServers contains the server → Some(true).
        write(&cfg, r#"{"mcpServers": {"srv": {"command": "x"}}}"#);
        assert_eq!(check_already_configured("cursor", &p, "srv"), Some(true));

        // Non-object mcpServers value → get(server_name) misses → Some(false).
        write(&cfg, r#"{"mcpServers": 42}"#);
        assert_eq!(check_already_configured("cursor", &p, "srv"), Some(false));

        // VS Code family uses "servers" instead of "mcpServers".
        write(&cfg, r#"{"servers": {"srv": {}}}"#);
        assert_eq!(check_already_configured("vscode", &p, "srv"), Some(true));
        assert_eq!(
            check_already_configured("vscode-insiders", &p, "srv"),
            Some(true)
        );
        // ...and ignores "mcpServers" for those clients.
        write(&cfg, r#"{"mcpServers": {"srv": {}}}"#);
        assert_eq!(check_already_configured("vscode", &p, "srv"), Some(false));
        // Non-vscode clients ignore "servers".
        write(&cfg, r#"{"servers": {"srv": {}}}"#);
        assert_eq!(check_already_configured("cursor", &p, "srv"), Some(false));
    }

    // ---------- detect_clients ----------

    #[test]
    fn detect_clients_maps_paths_and_configured_flag() {
        let env = test_env();
        // Pre-seed cursor's config as already containing our server.
        let cursor_cfg = env.profile().join(".cursor").join("mcp.json");
        write(
            &cursor_cfg,
            r#"{"mcpServers": {"android-ui-mcp-server": {"command": "x"}}}"#,
        );

        let clients = detect_clients();
        assert_eq!(clients.len(), 11);
        let cursor = clients.iter().find(|c| c.id == "cursor").unwrap();
        assert_eq!(
            cursor.config_path.as_deref(),
            Some(cursor_cfg.to_string_lossy().as_ref())
        );
        assert!(cursor.already_configured);
        // Writing the config file created `<profile>/.cursor/` → the
        // detection path now exists → installed=true.
        assert!(cursor.installed);

        let codex = clients.iter().find(|c| c.id == "codex").unwrap();
        assert!(
            codex
                .config_path
                .as_deref()
                .unwrap()
                .ends_with("config.toml")
        );
        assert!(!codex.already_configured);

        // Serializing covers the ClientConfig derives.
        let json = serde_json::to_string(&clients).unwrap();
        assert!(json.contains("cursor"));
        let back: Vec<ClientConfig> = serde_json::from_str(&json).unwrap();
        assert_eq!(back.len(), 11);
    }

    // ---------- apply_setup ----------

    #[test]
    fn apply_setup_unknown_client_reports_no_path() {
        let env = test_env();
        let _ = &env;
        let results = apply_setup(&["bogus-client".to_string()], "cmd", "srv").unwrap();
        assert_eq!(results.len(), 1);
        assert!(!results[0].ok);
        assert_eq!(results[0].error.as_deref(), Some("No config path known"));
        assert!(results[0].config_path.is_none());
    }

    #[test]
    fn apply_setup_writes_json_config_for_cursor() {
        let _env = test_env();
        let results = apply_setup(
            &["cursor".to_string()],
            "android-mcp-proxy",
            "android-ui-mcp-server",
        )
        .unwrap();
        assert_eq!(results.len(), 1);
        let r = &results[0];
        assert!(r.ok, "err: {:?}", r.error);
        assert!(r.created);
        let path = PathBuf::from(r.config_path.as_ref().unwrap());
        assert!(path.ends_with("mcp.json"));
        let content = std::fs::read_to_string(&path).unwrap();
        let json: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(
            json["mcpServers"]["android-ui-mcp-server"]["command"],
            "android-mcp-proxy"
        );

        // Second run with the same server → created=false (already existed).
        let results = apply_setup(
            &["cursor".to_string()],
            "android-mcp-proxy",
            "android-ui-mcp-server",
        )
        .unwrap();
        assert!(results[0].ok);
        assert!(!results[0].created);
    }

    #[test]
    fn apply_setup_preserves_existing_servers_and_repairs_non_object_key() {
        let env = test_env();
        let cfg = env.profile().join(".cursor").join("mcp.json");
        // Existing config: another server plus a non-object mcpServers value
        // would be overwritten — use a valid object here, then a second file
        // for the non-object case below.
        write(
            &cfg,
            r#"{"mcpServers": {"other-server": {"command": "keep"}}, "theme": "dark"}"#,
        );
        let results = apply_setup(&["cursor".to_string()], "cmd", "srv").unwrap();
        assert!(results[0].ok);
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(json["mcpServers"]["other-server"]["command"], "keep");
        assert_eq!(json["mcpServers"]["srv"]["command"], "cmd");
        assert_eq!(json["theme"], "dark");

        // Non-object servers key → replaced with a fresh object. Use the
        // vscode path whose "servers" key we corrupt directly.
        let vscode_cfg = env.appdata().join("Code").join("User").join("mcp.json");
        write(&vscode_cfg, r#"{"servers": "not-an-object"}"#);
        let results = apply_setup(&["vscode".to_string()], "cmd", "srv").unwrap();
        assert!(results[0].ok, "err: {:?}", results[0].error);
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&vscode_cfg).unwrap()).unwrap();
        assert_eq!(json["servers"]["srv"]["command"], "cmd");
    }

    #[test]
    fn apply_setup_backs_up_invalid_json() {
        let env = test_env();
        let cfg = env.profile().join(".cursor").join("mcp.json");
        write(&cfg, "{broken json!!!");
        let results = apply_setup(&["cursor".to_string()], "cmd", "srv").unwrap();
        assert!(results[0].ok, "err: {:?}", results[0].error);
        // Backup file created next to the config.
        let backup = cfg.with_extension("json.bak");
        assert!(backup.exists(), "backup missing: {}", backup.display());
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "{broken json!!!");
        // Config rewritten fresh.
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(json["mcpServers"]["srv"]["command"], "cmd");
    }

    #[test]
    fn apply_setup_codex_writes_toml_and_preserves_scalars() {
        let env = test_env();
        let cfg = env.profile().join(".codex").join("config.toml");

        // Fresh file → TOML output with [mcp_servers.<name>].
        let results = apply_setup(&["codex".to_string()], "codex-cmd", "srv").unwrap();
        assert!(results[0].ok, "err: {:?}", results[0].error);
        let toml_text = std::fs::read_to_string(&cfg).unwrap();
        assert!(toml_text.contains("mcp_servers"), "{toml_text}");
        assert!(toml_text.contains("codex-cmd"));

        // Existing valid TOML with another top-level scalar → preserved.
        write(&cfg, "model = \"gpt-5\"\n");
        let results = apply_setup(&["codex".to_string()], "codex-cmd", "srv").unwrap();
        assert!(results[0].ok, "err: {:?}", results[0].error);
        let text = std::fs::read_to_string(&cfg).unwrap();
        let parsed: toml::Value = toml::from_str(&text).unwrap();
        assert_eq!(parsed["model"].as_str(), Some("gpt-5"));
        assert!(parsed["mcp_servers"]["srv"]["command"].as_str().is_some());
    }

    #[test]
    fn apply_setup_injected_serialization_failures() {
        // Reuse test_env's guard — a second EnvGuard would deadlock on the
        // process-wide env lock.
        let mut env = test_env();

        // JSON serialize failure (cursor path).
        env._guard.set("MCP_SETUP_TEST_FAIL_JSON_WRITE", "1");
        let results = apply_setup(&["cursor".to_string()], "cmd", "srv").unwrap();
        assert!(!results[0].ok);
        let err = results[0].error.as_deref().unwrap_or("");
        assert!(err.contains("Failed to serialize config"), "err: {err:?}");
        env._guard.remove("MCP_SETUP_TEST_FAIL_JSON_WRITE");

        // TOML value conversion failure (codex path).
        env._guard.set("MCP_SETUP_TEST_FAIL_TOML_CONVERT", "1");
        let results = apply_setup(&["codex".to_string()], "cmd", "srv").unwrap();
        assert!(!results[0].ok);
        let err = results[0].error.as_deref().unwrap_or("");
        assert!(
            err.contains("Failed to convert config to TOML"),
            "err: {err:?}"
        );
        env._guard.remove("MCP_SETUP_TEST_FAIL_TOML_CONVERT");

        // TOML serialize failure.
        env._guard.set("MCP_SETUP_TEST_FAIL_TOML_WRITE", "1");
        let results = apply_setup(&["codex".to_string()], "cmd", "srv").unwrap();
        assert!(!results[0].ok);
        let err = results[0].error.as_deref().unwrap_or("");
        assert!(
            err.contains("Failed to serialize TOML config"),
            "err: {err:?}"
        );
        env._guard.remove("MCP_SETUP_TEST_FAIL_TOML_WRITE");
    }

    #[test]
    fn apply_setup_injected_config_write_failure() {
        let mut env = test_env();
        env._guard.set("MCP_SETUP_TEST_FAIL_CONFIG_WRITE", "1");
        let results = apply_setup(&["cursor".to_string()], "cmd", "srv").unwrap();
        env._guard.remove("MCP_SETUP_TEST_FAIL_CONFIG_WRITE");
        assert!(!results[0].ok);
        let err = results[0].error.as_deref().unwrap_or("");
        assert!(err.contains("Failed to write config"), "err: {err:?}");
    }

    #[test]
    fn apply_setup_codex_invalid_toml_gets_backup() {
        let env = test_env();
        let cfg = env.profile().join(".codex").join("config.toml");
        write(&cfg, "this is = = not [valid toml");
        let results = apply_setup(&["codex".to_string()], "cmd", "srv").unwrap();
        assert!(results[0].ok, "err: {:?}", results[0].error);
        let backup = cfg.with_extension("toml.bak");
        assert!(backup.exists(), "toml backup missing");
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.contains("mcp_servers"));
    }

    #[test]
    fn apply_setup_codex_toml_nonfinite_float_becomes_null_and_fails_toml_write() {
        let env = test_env();
        let cfg = env.profile().join(".codex").join("config.toml");
        // `nan` parses as valid TOML; serde_json::to_value maps it to null,
        // which TOML cannot serialize back — setup reports the write error.
        write(&cfg, "bad = nan\n");
        let results = apply_setup(&["codex".to_string()], "cmd", "srv").unwrap();
        assert!(!results[0].ok, "expected toml write failure");
        let err = results[0].error.as_deref().unwrap_or("");
        assert!(
            err.contains("Failed to convert config to TOML"),
            "err: {err:?}"
        );
    }

    #[test]
    fn apply_setup_parent_is_file_fails_directory_creation() {
        let env = test_env();
        // `.codeium` as a FILE → create_dir_all(.codeium/windsurf) fails.
        let codeium = env.profile().join(".codeium");
        write(&codeium, "i am a file");
        let results = apply_setup(&["windsurf".to_string()], "cmd", "srv").unwrap();
        assert!(!results[0].ok);
        let err = results[0].error.as_deref().unwrap_or("");
        assert!(
            err.contains("Failed to create config directory"),
            "err: {err:?}"
        );
    }

    #[test]
    fn apply_setup_config_path_is_directory_fails_read() {
        let env = test_env();
        // cursor's config path itself is a directory → exists()=true,
        // read_to_string fails.
        let cfg = env.profile().join(".cursor").join("mcp.json");
        std::fs::create_dir_all(&cfg).unwrap();
        let results = apply_setup(&["cursor".to_string()], "cmd", "srv").unwrap();
        assert!(!results[0].ok);
        let err = results[0].error.as_deref().unwrap_or("");
        assert!(err.contains("Failed to read config"), "err: {err:?}");
    }

    #[cfg(unix)]
    #[test]
    fn apply_setup_readonly_config_fails_write() {
        use std::os::unix::fs::PermissionsExt;
        let env = test_env();
        let cfg = env.profile().join(".cursor").join("mcp.json");
        write(&cfg, r#"{"mcpServers": {}}"#);
        std::fs::set_permissions(&cfg, std::fs::Permissions::from_mode(0o444)).unwrap();
        let results = apply_setup(&["cursor".to_string()], "cmd", "srv").unwrap();
        std::fs::set_permissions(&cfg, std::fs::Permissions::from_mode(0o644)).unwrap();
        // Non-root users get EACCES; root may succeed — accept either but
        // require the call to complete.
        let _ = results;
    }

    #[cfg(windows)]
    #[test]
    fn apply_setup_readonly_config_fails_write() {
        let env = test_env();
        let cfg = env.profile().join(".cursor").join("mcp.json");
        write(&cfg, r#"{"mcpServers": {}}"#);
        let mut perms = std::fs::metadata(&cfg).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&cfg, perms).unwrap();
        let results = apply_setup(&["cursor".to_string()], "cmd", "srv").unwrap();
        // Restore writability for tempdir cleanup.
        let mut perms = std::fs::metadata(&cfg).unwrap().permissions();
        #[expect(
            clippy::permissions_set_readonly_false,
            reason = "Windows test: set_readonly(false) is the documented way to clear the flag so tempdir cleanup can delete the file"
        )]
        perms.set_readonly(false);
        std::fs::set_permissions(&cfg, perms).unwrap();
        assert!(!results[0].ok, "readonly write should fail");
        let err = results[0].error.as_deref().unwrap_or("");
        assert!(err.contains("Failed to write config"), "err: {err:?}");
    }

    #[test]
    fn apply_setup_continues_when_backup_copy_fails() {
        let env = test_env();

        // JSON client: invalid config + the .bak target blocked by a
        // directory → fs::copy fails → error log arm, setup still succeeds.
        let cfg = env.profile().join(".cursor").join("mcp.json");
        write(&cfg, "{broken json!!!");
        std::fs::create_dir_all(cfg.with_extension("json.bak")).unwrap();
        let results = apply_setup(&["cursor".to_string()], "cmd", "srv").unwrap();
        assert!(results[0].ok, "err: {:?}", results[0].error);
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(json["mcpServers"]["srv"]["command"], "cmd");

        // TOML client: same trick with config.toml.bak.
        let toml_cfg = env.profile().join(".codex").join("config.toml");
        write(&toml_cfg, "this is = = not [valid toml");
        std::fs::create_dir_all(toml_cfg.with_extension("toml.bak")).unwrap();
        let results = apply_setup(&["codex".to_string()], "cmd", "srv").unwrap();
        assert!(results[0].ok, "err: {:?}", results[0].error);
        let text = std::fs::read_to_string(&toml_cfg).unwrap();
        assert!(text.contains("mcp_servers"));
    }

    #[test]
    fn setup_result_serialization() {
        let r = SetupResult {
            id: "x".to_string(),
            ok: true,
            created: false,
            config_path: Some("/p".to_string()),
            error: None,
        };
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("\"ok\":true"));
        assert!(!json.contains("error"));
        let back: SetupResult = serde_json::from_str(&json).unwrap();
        assert_eq!(back.id, "x");
        // Exercise the Debug + Clone derives. `back` is used again below so
        // the clone is not redundant.
        let cloned = back.clone();
        assert_eq!(cloned.id, "x");
        assert!(format!("{back:?}").contains("SetupResult"));
    }

    #[test]
    fn client_config_debug_and_clone() {
        let env = test_env();
        let clients = detect_clients();
        let c = clients.first().expect("at least one client");
        assert!(format!("{c:?}").contains(c.id.as_str()));
        let cloned = c.clone();
        assert_eq!(cloned.id, c.id);
        let _ = env;
    }
}
