//! Emulator list cache with transport-neutral push updates.
//!
//! Replaces the frontend's 30-second HTTP polling of `/emulators` with a
//! publish/subscribe model: a background task refreshes the AVD list on a
//! fixed interval and publishes `AppEvent::EmulatorsUpdate` via the
//! `Diagnostics` event bus whenever the list actually changes.

use super::EmulatorAvd;
use crate::diagnostics::Diagnostics;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

/// How often the background task refreshes the AVD list.
const REFRESH_INTERVAL: Duration = Duration::from_secs(30);

/// Cached emulator state shared between the Tauri adapter and the broadcaster.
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

    /// Build and publish an `EmulatorsUpdate` event from the current cache.
    pub async fn broadcast(&self, diagnostics: &Diagnostics) {
        let state = self.inner.read().await;
        let success = state.error.is_none();
        diagnostics.emit_emulators_update(success, state.avds.clone(), state.error.clone());
    }
}

/// Spawn the background broadcaster that refreshes the AVD list on a fixed
/// interval and publishes `AppEvent::EmulatorsUpdate` when it changes.
pub fn spawn_emulator_broadcaster(diagnostics: Diagnostics, cache: EmulatorCache) {
    tokio::spawn(async move {
        // Initial refresh so clients get data immediately on connect.
        if cache.refresh().await {
            cache.broadcast(&diagnostics).await;
        }
        let mut interval = tokio::time::interval(REFRESH_INTERVAL);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            if cache.refresh().await {
                cache.broadcast(&diagnostics).await;
            }
        }
    });
}
