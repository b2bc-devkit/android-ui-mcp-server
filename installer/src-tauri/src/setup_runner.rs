// Setup tool runner — configures MCP clients by writing their config files
// directly. After the Tauri migration, the installed app no longer ships
// an Electron-based Node setup script; instead we write the JSON config
// files for each selected MCP client in-process.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// Get the MCP config file path for a given client ID.
fn get_config_path(client_id: &str) -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    let profile = std::env::var_os("USERPROFILE").map(PathBuf::from);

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
        "vscode" => Some(appdata?.join("Code").join("User").join("mcp.json")),
        "vscode-insiders" => Some(
            appdata?
                .join("Code - Insiders")
                .join("User")
                .join("mcp.json"),
        ),
        "codex" => Some(profile?.join(".codex").join("config.json")),
        "antigravity" => Some(
            profile?
                .join(".gemini")
                .join("antigravity")
                .join("settings.json"),
        ),
        _ => None,
    }
}

/// Run the MCP client setup.
/// Writes the server command into each selected client's config file.
pub fn run_setup(install_dir: &Path, client_ids: &[String]) -> Result<(), String> {
    if client_ids.is_empty() {
        log::info!("No MCP clients selected, skipping setup.");
        return Ok(());
    }

    // The server binary name that AI clients will spawn for stdio transport.
    let exe_name = "android-mcp-server";
    let server_name = "android-ui-mcp-server";
    let ids_str = client_ids.join(",");
    log::info!("Running MCP client setup for: {ids_str}");

    // The installed exe path is used as the command for clients that need
    // a full path (e.g. Claude Desktop). For clients that search PATH
    // (e.g. Claude Code, Cursor), the bare binary name suffices, but using
    // the full path is always safe.
    let exe_path = install_dir.join("Android UI MCP Server.exe");
    let server_command = if exe_path.exists() {
        exe_path.to_string_lossy().to_string()
    } else {
        log::warn!(
            "Server exe not found at {}; using bare name '{exe_name}'",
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
        if let Some(parent) = config_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create config directory for {client_id}: {e}"))?;
        }

        // Read existing config or create new
        let mut config: Value = if config_path.exists() {
            let content = std::fs::read_to_string(&config_path)
                .map_err(|e| format!("Failed to read config for {client_id}: {e}"))?;
            match serde_json::from_str(&content) {
                Ok(v) => v,
                Err(e) => {
                    log::warn!(
                        "Config for {client_id} is invalid JSON ({e}); creating backup and starting fresh."
                    );
                    let backup_path = config_path.with_extension("json.bak");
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

        // Write back
        let json = serde_json::to_string_pretty(&config)
            .map_err(|e| format!("Failed to serialize config for {client_id}: {e}"))?;
        std::fs::write(&config_path, json)
            .map_err(|e| format!("Failed to write config for {client_id}: {e}"))?;

        log::info!("  Configured {client_id} → {}", config_path.display());
    }

    log::info!("MCP client setup completed successfully");
    Ok(())
}
