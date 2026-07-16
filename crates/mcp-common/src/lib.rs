//! Shared utilities for the Android UI MCP Server.
//!
//! Used by both the main Tauri application and the installer:
//! - `scope` — install scope (CurrentUser / AllUsers)
//! - `detect` — find/kill existing installations
//! - `shortcuts` — Windows .lnk shortcut management
//! - `registry` — Windows uninstall registry entries
//! - `privilege` — elevation detection and relaunch
//! - `mcp_clients` — detect installed AI clients (Claude, Cursor, Windsurf, …)

#![deny(
    clippy::pedantic,
    clippy::perf,
    clippy::complexity,
    clippy::correctness,
    clippy::suspicious,
    clippy::style,
    clippy::nursery,
    warnings
)]
#![allow(
    clippy::module_name_repetitions,
    clippy::must_use_candidate,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::doc_markdown,
    clippy::similar_names,
    clippy::needless_pass_by_value
)]

pub mod detect;
pub mod mcp_clients;
#[cfg(windows)]
pub mod privilege;
#[cfg(windows)]
pub mod registry;
pub mod scope;
#[cfg(windows)]
pub mod shortcuts;

pub use detect::{find_existing_installations, kill_running_instances, ExistingInstall};
pub use mcp_clients::{detect_clients, McpClient};
pub use scope::InstallScope;
