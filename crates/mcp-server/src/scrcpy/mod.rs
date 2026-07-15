//! Scrcpy module — Live Preview (H.264 streaming + touch input).
//!
//! Replaces `src/scrcpy/scrcpyManager.ts`. Manages per-device scrcpy sessions
//! that push the scrcpy server binary to the device, establish an ADB reverse
//! tunnel, and stream H.264 video packets to the admin UI via WebSocket.

mod manager;
mod protocol;
mod server_binary;

pub use manager::{
    LivePreviewTouchInput, ScrcpySession, ScrcpySessionManager, ScrcpyVideoPacket, TouchAction,
};
pub use protocol::{
    encode_back_or_screen_on, encode_inject_keycode, encode_inject_scroll_event,
    encode_inject_text, encode_inject_touch_event, ACTION_CANCEL, ACTION_DOWN, ACTION_MOVE,
    ACTION_UP, KEYCODE_BACK, POINTER_ID_GENERIC_FINGER,
};
pub use server_binary::{
    ensure_server_binary, read_server_binary, server_jar_path, SCRCPY_SERVER_CLASS_NAME,
    SCRCPY_SERVER_REMOTE_PATH, SCRCPY_SERVER_VERSION,
};
