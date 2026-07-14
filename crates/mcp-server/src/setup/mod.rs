//! Setup module — MCP client detection and configuration.

mod mcp_config;

pub use mcp_config::{apply_setup, detect_clients, ClientConfig};
