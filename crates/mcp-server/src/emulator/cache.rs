//! Emulator list cache with Socket.IO push updates.
//!
//! Replaces the frontend's 30-second HTTP polling of `/emulators` with a
//! publish/subscribe model: a background task refreshes the AVD list on a
//! fixed interval and broadcasts `emulators-update` events via Socket.IO
//! whenever the list actually changes. Clients can also request an immediate
//! refresh by emitting the `request-emulators-refresh` event.

use super::EmulatorAvd;
use socketioxide::SocketIo;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

/// How often the background task refreshes the AVD list.
const REFRESH_INTERVAL: Duration = Duration::from_secs(30);

/// Cached emulator state shared between the HTTP handler and the broadcaster.
#[derive(Clone, Default)]
pub struct EmulatorCache {
    inner: Arc<RwLock<EmulatorCacheState>>,
}

/// The cached snapshot of the emulator list.
struct EmulatorCacheState {
    avds: Vec<EmulatorAvd>,
    /// Last error from `list_avds()`, if any (e.g. SDK missing).
    error: Option<String>,
    /// Whether at least one refresh has completed.
    initialized: bool,
    last_refresh: Instant,
}

impl Default for EmulatorCacheState {
    fn default() -> Self {
        Self {
            avds: Vec::new(),
            error: None,
            initialized: false,
            last_refresh: Instant::now()
                .checked_sub(REFRESH_INTERVAL)
                .unwrap_or_else(Instant::now),
        }
    }
}

/// Payload broadcast to clients on `emulators-update`.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct EmulatorsUpdatePayload {
    success: bool,
    avds: Vec<EmulatorAvd>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

impl EmulatorCache {
    /// Create a new, empty cache.
    pub fn new() -> Self {
        Self::default()
    }

    /// Read the current cached state (avds + error).
    pub async fn snapshot(&self) -> (Vec<EmulatorAvd>, Option<String>) {
        let state = self.inner.read().await;
        (state.avds.clone(), state.error.clone())
    }

    /// Refresh the cache by calling `list_avds()`. Returns `true` if the AVD
    /// list changed (by content) since the last refresh.
    pub async fn refresh(&self) -> bool {
        let result = super::list_avds().await;
        let mut state = self.inner.write().await;
        let changed = match result {
            Ok(avds) => {
                let changed = !state.initialized || avds != state.avds;
                state.avds = avds;
                state.error = None;
                state.initialized = true;
                changed
            }
            Err(e) => {
                let changed = state.error.as_deref() != Some(e.as_str());
                state.error = Some(e);
                state.initialized = true;
                changed
            }
        };
        state.last_refresh = Instant::now();
        changed
    }

    /// Build the broadcast payload from the current cache.
    async fn payload(&self) -> EmulatorsUpdatePayload {
        let state = self.inner.read().await;
        state.error.as_ref().map_or_else(
            || EmulatorsUpdatePayload {
                success: true,
                avds: state.avds.clone(),
                error: None,
            },
            |error| EmulatorsUpdatePayload {
                success: false,
                avds: state.avds.clone(),
                error: Some(error.clone()),
            },
        )
    }
}

/// Spawn the background broadcaster that refreshes the AVD list on a fixed
/// interval and emits `emulators-update` via Socket.IO when it changes.
pub fn spawn_emulator_broadcaster(io: SocketIo, cache: EmulatorCache) {
    tokio::spawn(async move {
        // Initial refresh so clients get data immediately on connect.
        if cache.refresh().await {
            let payload = cache.payload().await;
            let _ = io.emit("emulators-update", &payload).await;
        }
        let mut interval = tokio::time::interval(REFRESH_INTERVAL);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            if cache.refresh().await {
                let payload = cache.payload().await;
                let _ = io.emit("emulators-update", &payload).await;
            }
        }
    });
}
