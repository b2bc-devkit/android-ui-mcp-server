//! Shared utilities for the Android UI MCP Server.
//!
//! Used by both the main Tauri application and the installer:
//! - `scope` — install scope (CurrentUser / AllUsers)
//! - `detect` — find/kill existing installations
//! - `shortcuts` — Windows .lnk shortcut management
//! - `registry` — Windows uninstall registry entries
//! - `privilege` — elevation detection and relaunch
//! - `mcp_clients` — detect installed AI clients (Claude, Cursor, Windsurf, …)

// `EnvGuard` and friends must stay alive for the whole test to keep
// process-global state (environment, registry, elevation override)
// isolated; dropping them at their last use would release the lock while
// the test still depends on the mutated state.
#![cfg_attr(
    test,
    allow(
        clippy::significant_drop_tightening,
        reason = "test guards must stay alive for the whole test body"
    )
)]

/// Detection of existing installations and running processes.
pub mod detect;
/// Detection of installed AI MCP clients (Claude, Cursor, Windsurf, ...).
pub mod mcp_clients;
#[cfg(windows)]
/// Elevation detection and UAC relaunch helpers (Windows only).
pub mod privilege;
pub mod process;
pub mod project_info;
#[cfg(windows)]
/// Windows uninstall-registry entry management (Windows only).
pub mod registry;
/// Install scope selection: per-user vs all-users.
pub mod scope;
#[cfg(windows)]
/// Desktop and Start Menu .lnk shortcut management (Windows only).
pub mod shortcuts;
#[cfg(test)]
mod testutil;

pub use detect::{ExistingInstall, find_existing_installations, kill_running_instances};
pub use mcp_clients::{McpClient, detect_clients};
pub use project_info::{GITHUB_OWNER, GITHUB_REPO, GITHUB_URL, release_url};
pub use scope::InstallScope;
