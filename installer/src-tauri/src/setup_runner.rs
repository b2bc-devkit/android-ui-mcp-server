// Setup tool runner — configures MCP clients by running the Electron binary
// in ELECTRON_RUN_AS_NODE mode with the compiled setup/index.js script.

use std::path::PathBuf;
use std::process::Command;

/// Run the MCP client setup tool.
/// This configures the selected AI tools to use our MCP server.
///
/// TODO: After the Tauri migration, the installed app no longer ships
/// `resources/app.asar.unpacked/dist/setup/index.js` (that was an Electron
/// artifact). Setup should be reimplemented to call the Rust
/// `mcp_server::setup::apply_setup()` function directly (or via a small
/// CLI subcommand of the Tauri binary) instead of spawning a Node script.
pub fn run_setup(install_dir: &PathBuf, client_ids: &[String]) -> Result<(), String> {
    if client_ids.is_empty() {
        log::info!("No MCP clients selected, skipping setup.");
        return Ok(());
    }

    let exe_path = install_dir.join("Android UI MCP Server.exe");
    let setup_script = install_dir
        .join("resources")
        .join("app.asar.unpacked")
        .join("dist")
        .join("setup")
        .join("index.js");
    let server_entry = install_dir
        .join("resources")
        .join("app.asar.unpacked")
        .join("dist")
        .join("index.js");

    let ids_str = client_ids.join(",");

    log::info!("Running MCP client setup for: {}", ids_str);
    log::info!("  exe: {}", exe_path.display());
    log::info!("  setup script: {}", setup_script.display());

    let output = Command::new(&exe_path)
        .arg(&setup_script)
        .arg("apply")
        .arg("--ids")
        .arg(&ids_str)
        .arg("--exec-path")
        .arg(&exe_path)
        .arg("--server-entry")
        .arg(&server_entry)
        .env("ELECTRON_RUN_AS_NODE", "1")
        .output()
        .map_err(|e| format!("Failed to run setup tool: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        log::error!("Setup tool failed (exit code {:?})", output.status.code());
        log::error!("  stdout: {}", stdout);
        log::error!("  stderr: {}", stderr);
        return Err(format!(
            "MCP client configuration failed (exit code {:?})",
            output.status.code()
        ));
    }

    log::info!("MCP client setup completed successfully");
    Ok(())
}
