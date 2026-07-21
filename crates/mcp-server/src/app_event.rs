//! Transport-neutral application events published by `Diagnostics`,
//! `EmulatorCache` and other domain services.
//!
//! `AppCore` owns a `tokio::sync::broadcast::Sender<AppEvent>`. Thin transport
//! adapters (Tauri IPC, HTTP/Socket.IO during migration) subscribe to the
//! channel and forward events to their clients. The domain code never imports
//! `tauri` or any HTTP/WebSocket framework — it only knows this enum.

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::Snapshot;

    fn empty_snapshot() -> Snapshot {
        Snapshot::default()
    }

    #[test]
    fn revision_returns_zero_for_non_revision_events() {
        let log = AppEvent::Log {
            line: "hello".to_string(),
        };
        assert_eq!(log.revision(), 0);

        let progress = AppEvent::AdbDownloadProgress {
            stage: "downloading".to_string(),
            message: "50%".to_string(),
            progress: 50,
        };
        assert_eq!(progress.revision(), 0);
    }

    #[test]
    fn revision_returns_embedded_value_for_revision_events() {
        let snap = AppEvent::Snapshot {
            revision: 42,
            snapshot: empty_snapshot(),
        };
        assert_eq!(snap.revision(), 42);

        let state = AppEvent::ServerState {
            revision: 7,
            state: "stopping".to_string(),
        };
        assert_eq!(state.revision(), 7);
    }

    #[test]
    fn revision_is_const_fn() {
        // `revision()` is declared `const fn` — the compiler verifies this
        // at the definition site. Here we just confirm it behaves correctly
        // for a non-revision variant.
        let log = AppEvent::Log {
            line: "x".to_string(),
        };
        assert_eq!(log.revision(), 0);
    }

    #[test]
    fn log_event_serializes_with_camel_case_tag() {
        let event = AppEvent::Log {
            line: "test line".to_string(),
        };
        let json = serde_json::to_string(&event).expect("serialize");
        // `tag = "kind"` → `{"kind":"log","line":"test line"}`
        assert!(json.contains("\"kind\":\"log\""));
        assert!(json.contains("\"line\":\"test line\""));
    }

    #[test]
    fn snapshot_revision_is_skipped_during_serialization() {
        let event = AppEvent::Snapshot {
            revision: 123,
            snapshot: empty_snapshot(),
        };
        let json = serde_json::to_string(&event).expect("serialize");
        // `#[serde(skip)]` on the `revision` field → must not appear in JSON.
        assert!(!json.contains("\"revision\""));
    }

    #[test]
    fn adb_download_progress_serializes_all_fields() {
        let event = AppEvent::AdbDownloadProgress {
            stage: "extracting".to_string(),
            message: "done".to_string(),
            progress: 100,
        };
        let json = serde_json::to_string(&event).expect("serialize");
        assert!(json.contains("\"stage\":\"extracting\""));
        assert!(json.contains("\"progress\":100"));
    }

    #[test]
    fn emulators_update_omits_error_when_none() {
        let event = AppEvent::EmulatorsUpdate {
            success: true,
            avds: vec![],
            error: None,
        };
        let json = serde_json::to_string(&event).expect("serialize");
        assert!(!json.contains("\"error\""));
    }

    #[test]
    fn emulators_update_includes_error_when_some() {
        let event = AppEvent::EmulatorsUpdate {
            success: false,
            avds: vec![],
            error: Some("boom".to_string()),
        };
        let json = serde_json::to_string(&event).expect("serialize");
        assert!(json.contains("\"error\":\"boom\""));
    }

    #[test]
    fn image_install_progress_uses_type_field_for_kind() {
        let event = AppEvent::ImageInstallProgress {
            kind: ImageInstallKind::Done,
            package: "system-images;android-34".to_string(),
            line: None,
            error: None,
        };
        let json = serde_json::to_string(&event).expect("serialize");
        // `#[serde(rename = "type")]` + `rename_all = "lowercase"` → `"type":"done"`.
        assert!(json.contains("\"type\":\"done\""));
        assert!(json.contains("\"package\":\"system-images;android-34\""));
    }
}
