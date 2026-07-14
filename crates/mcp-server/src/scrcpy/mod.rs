//! Scrcpy module — Live Preview (H.264 streaming + touch input).
//!
//! Replaces `src/scrcpy/scrcpyManager.ts`. Manages per-device scrcpy sessions
//! that push the scrcpy server binary to the device, establish an ADB reverse
//! tunnel, and stream H.264 video packets to the admin UI via WebSocket.

#![allow(clippy::unused_async)] // async will be needed when scrcpy protocol is implemented

mod manager;

pub use manager::{LivePreviewTouchInput, ScrcpySession, ScrcpySessionManager};
