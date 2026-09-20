//! Setup module — MCP client detection and configuration.

mod mcp_config;

pub use mcp_config::{ClientConfig, apply_setup, detect_clients};
