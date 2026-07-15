//! MCP client configuration — detect installed AI clients and write MCP config.
//!
//! Replaces `src/setup/index.ts` + `src/setup/mcpClients.ts` + `src/setup/mcpConfig.ts`.
//! Uses `mcp_common::mcp_clients` for detection (shared with installer).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Configuration for a single MCP client.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClientConfig {
    pub id: String,
    pub display_name: String,
    pub installed: bool,
    pub config_path: Option<String>,
}

/// Detect all installed MCP clients.
pub fn detect_clients() -> Vec<ClientConfig> {
    mcp_common::detect_clients()
        .into_iter()
        .map(|c| ClientConfig {
            config_path: get_config_path(&c.id),
            id: c.id,
            display_name: c.display_name,
            installed: c.installed,
        })
        .collect()
}

/// Get the MCP config file path for a given client.
fn get_config_path(client_id: &str) -> Option<String> {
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
                .join("config.json")
                .to_string_lossy()
                .to_string(),
        ),
        _ => None,
    }
}

/// Apply MCP server configuration to selected clients.
/// Writes the server command into each client's config file.
pub fn apply_setup(
    client_ids: &[String],
    server_command: &str,
    server_name: &str,
) -> Result<Vec<String>, String> {
    let mut messages = Vec::new();

    for client_id in client_ids {
        let Some(config_path) = get_config_path(client_id) else {
            messages.push(format!("  Skipped {client_id}: no config path known"));
            continue;
        };

        let path = PathBuf::from(&config_path);

        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create config directory for {client_id}: {e}"))?;
        }

        // Read existing config or create new
        let mut config: serde_json::Value = if path.exists() {
            let content = std::fs::read_to_string(&path)
                .map_err(|e| format!("Failed to read config for {client_id}: {e}"))?;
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
        } else {
            serde_json::json!({})
        };

        // VS Code uses a separate mcp.json file with a "servers" key (not
        // "mcpServers"). All other clients use "mcpServers".
        let servers_key = if client_id == "vscode" || client_id == "vscode-insiders" {
            "servers"
        } else {
            "mcpServers"
        };

        // Ensure the servers key exists and is an object (not null or other type)
        match config.get(servers_key) {
            Some(serde_json::Value::Object(_)) => {} // already correct
            _ => {
                config[servers_key] = serde_json::json!({});
            }
        }

        // Add/update our server entry
        config[servers_key][server_name] = serde_json::json!({
            "command": server_command,
            "args": [],
        });

        // Write back
        let json = serde_json::to_string_pretty(&config)
            .map_err(|e| format!("Failed to serialize config for {client_id}: {e}"))?;
        std::fs::write(&path, json)
            .map_err(|e| format!("Failed to write config for {client_id}: {e}"))?;

        messages.push(format!("  Configured {client_id} → {config_path}"));
    }

    Ok(messages)
}
