//! Android UI MCP Server — Rust backend (domain library).
//!
//! Provides 83 MCP tools for Android device automation:
//! - 22 ADB tools (shell, install, screenshot, logcat, WiFi, port forwarding, …)
//! - 32 UI tools (click, swipe, getTree, OCR, image matching, clipboard, …)
//! - 28 Playwright/WebView tools (click, eval, React tree, scroll, …)
//! - 1 diagnostics tool (the server's own internal log stream)
//!
//! This crate is a **transport-neutral domain library**. It does not depend on
//! `tauri` or any HTTP/WebSocket framework. Two thin adapters consume it:
//! - `android-ui-mcp-server-app` (Tauri) — the singleton desktop host that owns
//!   `AppCore`, the MCP TCP listener, tray and lifecycle.
//! - `android-mcp-proxy` — a tiny stdio ↔ localhost TCP bridge spawned per AI
//!   client.
//!
//! The Tauri adapter subscribes to `Diagnostics::subscribe()` (a
//! `broadcast::Receiver<AppEvent>`) and forwards events to a single frontend
//! `Channel<UiEvent>`.

pub mod adb;
pub mod app_event;
pub mod daemon;
pub mod diagnostics;
pub mod emulator;
pub mod json_rpc;
pub mod pairing;
pub mod playwright;
pub mod process;
pub mod runtime_assets;
pub mod scrcpy;
pub mod setup;
#[cfg(any(test, feature = "test-util"))]
#[doc(hidden)]
pub mod testutil;
pub mod tools;
pub mod ui;
pub mod webview;

pub use daemon::{DaemonLifecycle, can_connect};
pub use json_rpc::run_json_rpc;
