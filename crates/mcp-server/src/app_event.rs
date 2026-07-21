//! Transport-neutral application events published by `Diagnostics`,
//! `EmulatorCache` and other domain services.
//!
//! `AppCore` owns a `tokio::sync::broadcast::Sender<AppEvent>`. Thin transport
//! adapters (Tauri IPC, HTTP/Socket.IO during migration) subscribe to the
//! channel and forward events to their clients. The domain code never imports
//! `socketioxide`, `axum` or `tauri` — it only knows this enum.

use crate::diagnostics::{AdbRuntime, Snapshot};
use crate::emulator::EmulatorAvd;
use serde::Serialize;

/// One event published on the application event bus.
///
/// Variants mirror the previous Socket.IO event names so the Tauri adapter can
/// map them 1:1 to a single `Channel<UiEvent>` on the frontend.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum AppEvent {
    /// Full diagnostics snapshot (replaces `diagnostic-snapshot`).
    Snapshot {
        #[serde(skip)]
        revision: u64,
        snapshot: Snapshot,
    },
    /// Single log line (replaces `diagnostic-log`).
    Log { line: String },
    /// ADB runtime info changed (replaces `adb-runtime-update`).
    AdbRuntimeUpdate {
        #[serde(skip)]
        revision: u64,
        runtime: AdbRuntime,
    },
    /// ADB download progress (replaces `adb-download-progress`).
    AdbDownloadProgress {
        stage: String,
        message: String,
        progress: u64,
    },
    /// Emulator list changed (replaces `emulators-update`).
    EmulatorsUpdate {
        success: bool,
        avds: Vec<EmulatorAvd>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// System image install progress (replaces `image-install-progress`).
    ImageInstallProgress {
        #[serde(rename = "type")]
        kind: ImageInstallKind,
        package: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        line: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// Server lifecycle state changed (e.g. `stopping`).
    ServerState {
        #[serde(skip)]
        revision: u64,
        state: String,
    },
}

/// Stage of an image install progress event.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageInstallKind {
    Progress,
    Done,
    Error,
}

impl AppEvent {
    /// Revision accessor used by adapters that want to forward the monotonic
    /// counter to the frontend (e.g. `UiEvent::Snapshot { revision, .. }`).
    pub const fn revision(&self) -> u64 {
        match self {
            Self::Snapshot { revision, .. }
            | Self::AdbRuntimeUpdate { revision, .. }
            | Self::ServerState { revision, .. } => *revision,
            _ => 0,
        }
    }
}
