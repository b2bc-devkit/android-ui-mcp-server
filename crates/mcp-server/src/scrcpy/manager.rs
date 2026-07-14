//! Scrcpy session manager — per-device Live Preview sessions.
//!
//! Replaces `src/scrcpy/scrcpyManager.ts`. Uses `adb_client` to push the
//! scrcpy server binary and establish the video/control streams.
//!
//! Reference implementation: `rust-ws-scrcpy` (github.com/Creeeeeeeeeeper/rust-ws-scrcpy)

use crate::adb::AdbManager;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

/// A single normalized (0..1) touch/pointer event from the Live Preview UI.
#[derive(Clone, Debug)]
pub struct LivePreviewTouchInput {
    pub action: TouchAction,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub enum TouchAction {
    Down,
    Move,
    Up,
    Cancel,
}

/// A single active scrcpy session for one device serial.
#[derive(Clone)]
pub struct ScrcpySession {
    pub serial: String,
    pub video_width: u32,
    pub video_height: u32,
    // TODO: video stream channel + control stream channel
}

impl ScrcpySession {
    /// Start the scrcpy server on the device and begin streaming video.
    pub async fn start(manager: &AdbManager, serial: &str) -> Result<Self, String> {
        // 1. Push scrcpy server binary to device
        // 2. Set up ADB reverse tunnel
        // 3. Start scrcpy server with options (video: true, control: true, codec: h264)
        // 4. Connect to video + control sockets
        // For now, return a placeholder — full implementation requires
        // scrcpy protocol parsing (header + H.264 Annex B packets)

        // Query screen size
        let result = manager.shell(Some(serial), "wm size");
        let (width, height) = result.output.as_ref().map_or((1080, 1920), |output| {
            parse_screen_size(output).unwrap_or((1080, 1920))
        });

        log::info!("Scrcpy session started for {serial} ({width}x{height})");

        Ok(Self {
            serial: serial.to_string(),
            video_width: width,
            video_height: height,
        })
    }

    /// Send a normalized touch/pointer event to the device via the control socket.
    pub async fn inject_touch(&self, _input: LivePreviewTouchInput) -> Result<(), String> {
        // TODO: Format scrcpy control message and send via control socket
        // Scrcpy control protocol: type (1 byte) + action (1 byte) + pointerId (8 bytes) +
        //   x (4 bytes) + y (4 bytes) + videoWidth (4 bytes) + videoHeight (4 bytes) +
        //   pressure (2 bytes) + actionButton (4 bytes) + buttons (4 bytes)
        Err("scrcpy touch injection not yet implemented".to_string())
    }

    /// Send a "back" key press to the device.
    pub async fn inject_back(&self) -> Result<(), String> {
        // TODO: Send BACK_OR_SCREEN_ON control message
        Err("scrcpy back injection not yet implemented".to_string())
    }

    /// Stop the scrcpy server and release all resources.
    pub async fn stop(&self) -> Result<(), String> {
        log::info!("Scrcpy session stopped for {}", self.serial);
        Ok(())
    }
}

fn parse_screen_size(output: &str) -> Option<(u32, u32)> {
    // Parse "Physical size: 1080x1920"
    for line in output.lines() {
        if line.contains("Physical size:") {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() == 2 {
                let dims: Vec<u32> = parts[1]
                    .trim()
                    .split('x')
                    .filter_map(|s| s.trim().parse().ok())
                    .collect();
                if dims.len() == 2 {
                    return Some((dims[0], dims[1]));
                }
            }
        }
    }
    None
}

/// Registry of active Live Preview sessions, keyed by device serial.
pub struct ScrcpySessionManager {
    sessions: Arc<Mutex<HashMap<String, ScrcpySession>>>,
}

impl Default for ScrcpySessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrcpySessionManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn start(&self, serial: &str) -> Result<(), String> {
        let manager = AdbManager::new()?;
        let session = ScrcpySession::start(&manager, serial).await?;
        self.sessions
            .lock()
            .await
            .insert(serial.to_string(), session);
        Ok(())
    }

    pub async fn stop(&self, serial: &str) -> Result<(), String> {
        let session = self.sessions.lock().await.remove(serial);
        if let Some(session) = session {
            session.stop().await?;
        }
        Ok(())
    }

    pub async fn inject_touch(
        &self,
        serial: &str,
        input: LivePreviewTouchInput,
    ) -> Result<(), String> {
        // Clone the session reference out of the lock so we don't hold the
        // mutex during the await on inject_touch (which would block start/stop).
        // ScrcpySession is currently a placeholder — when fully implemented,
        // it will hold an mpsc::Sender that can be cloned cheaply.
        let session = {
            let sessions = self.sessions.lock().await;
            sessions.get(serial).cloned()
        };
        if let Some(session) = session {
            session.inject_touch(input).await
        } else {
            Err(format!("No active scrcpy session for {serial}"))
        }
    }
}
