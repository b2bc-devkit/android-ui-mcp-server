//! MCP client configuration — detect installed AI clients and write MCP config.
//!
//! Replaces `src/setup/index.ts` + `src/setup/mcpClients.ts` + `src/setup/mcpConfig.ts`.
//! Uses `mcp_common::mcp_clients` for detection (shared with installer).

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
    mcp_common::detect_clients()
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
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    let profile = std::env::var_os("USERPROFILE").map(PathBuf::from);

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
                        serde_json::to_value(&toml_val).unwrap_or_else(|_| serde_json::json!({}))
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
            let toml_val: toml::Value = match serde_json::from_value(config.clone()) {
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
            match toml::to_string_pretty(&toml_val) {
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
            match serde_json::to_string_pretty(&config) {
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
        if let Err(e) = std::fs::write(&path, output) {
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
