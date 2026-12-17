//! Tools module — all 83 MCP tool implementations.

#![allow(
    clippy::missing_const_for_fn,
    clippy::ptr_arg,
    clippy::needless_raw_string_hashes,
    clippy::unnecessary_wraps,
    clippy::unnecessary_literal_bound,
    reason = "tool trait shape is fixed: execute returns ToolResult, args borrow &str, trait methods cannot be const"
)]

pub mod registry;

pub mod adb;
pub mod diag;
pub mod pw;
pub mod ui;

pub use registry::{McpTool, ToolDefinition, ToolRegistry, ToolResult};
