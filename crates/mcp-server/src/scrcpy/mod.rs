//! Scrcpy module — Live Preview (H.264 streaming + touch input).
//!
//! Replaces `src/scrcpy/scrcpyManager.ts`. Manages per-device scrcpy sessions
//! that push the scrcpy server binary to the device, establish an ADB reverse
//! tunnel, and stream H.264 video packets to the admin UI via WebSocket.

mod manager;
mod protocol;
mod server_binary;

use std::sync::LazyLock;

pub use manager::{
    LivePreviewTouchInput, ScrcpySession, ScrcpySessionManager, ScrcpySessionStatus,
    ScrcpyStartupPhase, ScrcpyStartupStatus, ScrcpyStreamOptions, ScrcpyVideoPacket, TouchAction,
};
pub use protocol::{
    ACTION_CANCEL, ACTION_DOWN, ACTION_MOVE, ACTION_UP, KEYCODE_BACK, POINTER_ID_GENERIC_FINGER,
    encode_back_or_screen_on, encode_inject_keycode, encode_inject_scroll_event,
    encode_inject_text, encode_inject_touch_event,
};
pub use server_binary::{
    SCRCPY_SERVER_CLASS_NAME, SCRCPY_SERVER_REMOTE_PATH, SCRCPY_SERVER_VERSION,
    ensure_server_binary, read_server_binary, server_jar_path,
};

static GLOBAL: LazyLock<ScrcpySessionManager> = LazyLock::new(ScrcpySessionManager::new);

/// Process-wide scrcpy session registry — shared between the Tauri runtime
/// (start/stop commands) and diagnostics (status reporting), mirroring
/// [`crate::ui::uia2_server::servers`].
pub fn scrcpy() -> &'static ScrcpySessionManager {
    &GLOBAL
}

#[cfg(test)]
mod tests {
    /// The global registry is a single shared instance.
    #[test]
    fn global_scrcpy_registry_is_shared() {
        let a = super::scrcpy();
        let b = super::scrcpy();
        assert!(std::ptr::eq(a, b));
    }
}
