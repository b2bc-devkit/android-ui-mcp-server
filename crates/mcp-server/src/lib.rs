//! Android UI MCP Server — Rust backend (domain library).
//!
//! Provides 82 MCP tools for Android device automation:
//! - 22 ADB tools (shell, install, screenshot, logcat, WiFi, port forwarding, …)
//! - 32 UI tools (click, swipe, getTree, OCR, image matching, clipboard, …)
//! - 28 Playwright/WebView tools (click, eval, React tree, scroll, …)
//!
//! This crate is a **transport-neutral domain library**. It does not depend on
//! `axum`, `socketioxide` or `tauri`. Two thin adapters consume it:
//! - `android-ui-mcp-server-app` (Tauri) — the singleton desktop host that owns
//!   `AppCore`, the MCP TCP listener, tray and lifecycle.
//! - `android-mcp-proxy` — a tiny stdio ↔ localhost TCP bridge spawned per AI
//!   client.
//!
//! The Tauri adapter subscribes to `Diagnostics::subscribe()` (a
//! `broadcast::Receiver<AppEvent>`) and forwards events to a single frontend
//! `Channel<UiEvent>`.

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
    clippy::module_name_repetitions, // e.g. adb::AdbManager is fine
    clippy::must_use_candidate, // too noisy for tool result types
    clippy::missing_errors_doc, // too noisy for internal functions
    clippy::missing_panics_doc, // too noisy
    clippy::doc_markdown, // too many false positives with Android/ADB
    clippy::cast_possible_truncation, // intentional casts in coordinate handling
    clippy::cast_possible_wrap, // intentional casts
    clippy::cast_sign_loss, // intentional casts
    clippy::cast_precision_loss, // intentional casts
    clippy::cast_lossless, // too noisy
    clippy::similar_names, // too noisy
    clippy::too_many_lines, // tool implementations are naturally long
    clippy::struct_excessive_bools, // tool args mirror JSON schema
    clippy::redundant_pub_crate, // not always redundant
    clippy::needless_pass_by_value, // axum handlers need owned types
    clippy::future_not_send, // tokio + axum don't require Send futures everywhere
    clippy::used_underscore_binding, // convention for unused params
)]

pub mod adb;
pub mod app_event;
pub mod daemon;
pub mod diagnostics;
pub mod emulator;
pub mod json_rpc;
pub mod playwright;
pub mod scrcpy;
pub mod setup;
pub mod tools;
pub mod ui;
pub mod webview;

pub use daemon::{can_connect, read_mcp_port_file, remove_mcp_port_file, DaemonLifecycle};
pub use json_rpc::run_json_rpc;
