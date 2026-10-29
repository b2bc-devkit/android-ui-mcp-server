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
pub mod process;
pub mod project_info;
#[cfg(windows)]
pub mod registry;
pub mod scope;
#[cfg(windows)]
pub mod shortcuts;

pub use detect::{ExistingInstall, find_existing_installations, kill_running_instances};
pub use mcp_clients::{McpClient, detect_clients};
pub use project_info::{GITHUB_OWNER, GITHUB_REPO, GITHUB_URL, release_url};
pub use scope::InstallScope;
