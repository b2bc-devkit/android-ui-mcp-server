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
            .map(|v| serde_json::to_value(&v).unwrap_or_else(|_| serde_json::json!({})))
            .map_err(|e| format!("Invalid TOML: {e}"))
    } else {
        serde_json::from_str(&content).map_err(|e| format!("Invalid JSON: {e}"))
    }
}

/// Serialize a JSON Value to a config file string, handling both TOML and JSON.
fn write_config_string(config: &serde_json::Value, format: ConfigFormat) -> Result<String, String> {
    if matches!(format, ConfigFormat::Toml) {
        let toml_val: toml::Value = serde_json::from_value(config.clone())
            .map_err(|e| format!("Failed to convert to TOML: {e}"))?;
        toml::to_string_pretty(&toml_val).map_err(|e| format!("Failed to serialize TOML: {e}"))
    } else {
        serde_json::to_string_pretty(config).map_err(|e| format!("Failed to serialize JSON: {e}"))
    }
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
        if let Some(parent) = config_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create config directory for {client_id}: {e}"))?;
        }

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
