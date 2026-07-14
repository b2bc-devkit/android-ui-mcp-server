//! Tools module — all 82 MCP tool implementations.

#![allow(
    clippy::missing_const_for_fn, // tool trait methods can't be const
    clippy::ptr_arg, // tool args use &str
    clippy::needless_raw_string_hashes, // raw strings without hashes
    clippy::unnecessary_wraps, // tool execute returns ToolResult not Result
    clippy::unnecessary_literal_bound, // trait fn returning &str with literal
)]

pub mod registry;

pub mod adb;
pub mod pw;
pub mod ui;

pub use registry::{McpTool, ToolDefinition, ToolRegistry, ToolResult};
