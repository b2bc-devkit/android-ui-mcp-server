//! Setup module — MCP client detection and configuration.

pub(crate) mod mcp_clients;
mod mcp_config;

pub use mcp_config::{ClientConfig, apply_setup, detect_clients};
