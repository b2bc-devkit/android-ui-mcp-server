//! Emulator list cache with transport-neutral push updates.
//!
//! Replaces the frontend's 30-second HTTP polling of `/emulators` with a
//! publish/subscribe model: a background task refreshes the AVD list on a
//! fixed interval and on every ADB device-change notification (from
//! `adb track-devices`), and publishes `AppEvent::EmulatorsUpdate` via the
//! `Diagnostics` event bus whenever the list actually changes.

use super::EmulatorAvd;
use crate::diagnostics::Diagnostics;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock, broadcast};

/// How often the background task refreshes the AVD list when no device
/// change is observed (fallback if `track-devices` is unavailable).
const REFRESH_INTERVAL: Duration = Duration::from_secs(30);
/// Settle window after a device-change notification: `track-devices` fires
/// several times while an emulator boots (offline → device), so coalesce
/// bursts into a single `list_avds()` run.
const DEVICE_CHANGE_DEBOUNCE: Duration = Duration::from_millis(500);

/// Cached emulator state shared between the Tauri adapter and the broadcaster.
#[derive(Clone, Default, Debug)]
pub struct EmulatorCache {
    inner: Arc<RwLock<EmulatorCacheState>>,
    /// Serializes `refresh()` runs: the broadcaster (interval tick or
    /// device-change) and UI commands (`emulators.*` handlers) may all
    /// trigger a refresh at once, and `list_avds()` can spawn the
    /// multi-second `avdmanager` — overlapping runs must not happen.
    refresh_lock: Arc<Mutex<()>>,
}

/// The cached snapshot of the emulator list.
#[derive(Debug)]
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
        log::trace!("[emulator_cache::new] entered");
        Self::default()
    }

    /// Read the current cached state (avds + error).
    pub async fn snapshot(&self) -> (Vec<EmulatorAvd>, Option<String>) {
        log::trace!("[emulator_cache::snapshot] entered");
        let state = self.inner.read().await;
        let result = (state.avds.clone(), state.error.clone());
        drop(state);
        log::debug!(
            "[emulator_cache::snapshot] returning {} AVD(s), error={:?}",
            result.0.len(),
            result.1
        );
        result
    }

    /// Refresh the cache by calling `list_avds()`. Returns `true` if the AVD
    /// list changed (by content) since the last refresh.
    ///
    /// Concurrent calls serialize on `refresh_lock`: a queued caller still
    /// runs its own `list_avds()` afterwards — its trigger is never
    /// coalesced away, so a device appearing mid-run is always observed by
    /// the follow-up pass.
    pub async fn refresh(&self) -> bool {
        log::trace!("[emulator_cache::refresh] entered");
        let _refresh_guard = self.refresh_lock.lock().await;
        let result = super::list_avds().await;
        let mut state = self.inner.write().await;
        let changed = match result {
            Ok(avds) => {
                let changed = !state.initialized || avds != state.avds;
                log::log!(
                    if changed {
                        log::Level::Debug
                    } else {
                        log::Level::Trace
                    },
                    "[emulator_cache::refresh] list_avds succeeded: {} AVD(s), changed={changed}",
                    avds.len()
                );
                state.avds = avds;
                state.error = None;
                state.initialized = true;
                changed
            }
            Err(e) => {
                let changed = state.error.as_deref() != Some(e.as_str());
                log::warn!("[emulator_cache::refresh] list_avds failed: {e}, changed={changed}");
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
        log::trace!("[emulator_cache::broadcast] entered");
        let state = self.inner.read().await;
        let success = state.error.is_none();
        log::debug!(
            "[emulator_cache::broadcast] publishing EmulatorsUpdate: success={success}, {} AVD(s)",
            state.avds.len()
        );
        diagnostics.emit_emulators_update(success, state.avds.clone(), state.error.clone());
    }
}

/// Spawn the background broadcaster that refreshes the AVD list on every
/// ADB device-change notification (and on a fixed fallback interval) and
/// publishes `AppEvent::EmulatorsUpdate` when it changes.
pub fn spawn_emulator_broadcaster(diagnostics: Diagnostics, cache: EmulatorCache) {
    log::trace!("[emulator_cache::spawn_emulator_broadcaster] entered");
    log::info!(
        "[emulator_cache::spawn_emulator_broadcaster] spawning background broadcaster (interval={REFRESH_INTERVAL:?}, device-change driven)"
    );
    let mut device_changes = diagnostics.subscribe_device_changes();
    tokio::spawn(async move {
        // Initial refresh so clients get data immediately on connect.
        log::debug!("[emulator_cache::spawn_emulator_broadcaster] performing initial refresh");
        if cache.refresh().await {
            cache.broadcast(&diagnostics).await;
        }
        let mut interval = tokio::time::interval_at(
            tokio::time::Instant::now() + REFRESH_INTERVAL,
            REFRESH_INTERVAL,
        );
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    log::trace!("[emulator_cache::spawn_emulator_broadcaster] interval tick — refreshing");
                }
                changed = device_changes.recv() => {
                    if changed == Err(broadcast::error::RecvError::Closed) {
                        // Cannot happen while `diagnostics` (the sender) is
                        // alive, but never spin on a closed receiver.
                        device_changes = diagnostics.subscribe_device_changes();
                        continue;
                    }
                    tokio::time::sleep(DEVICE_CHANGE_DEBOUNCE).await;
                    while device_changes.try_recv().is_ok() {}
                    log::debug!("[emulator_cache::spawn_emulator_broadcaster] device change — refreshing");
                    interval.reset();
                }
            }
            if cache.refresh().await {
                cache.broadcast(&diagnostics).await;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_event::AppEvent;

    #[tokio::test]
    async fn new_cache_is_empty() {
        let cache = EmulatorCache::new();
        let (avds, error) = cache.snapshot().await;
        assert_eq!(avds, Vec::<EmulatorAvd>::new());
        assert!(error.is_none());
    }

    #[tokio::test]
    async fn broadcast_publishes_emulators_update_event() {
        let diagnostics = Diagnostics::new("test-emulator-cache");
        diagnostics.start_broadcaster();
        let mut rx = diagnostics.subscribe();
        let cache = EmulatorCache::new();
        // `broadcast` reads the current cache state and publishes an event.
        cache.broadcast(&diagnostics).await;
        let event = rx.recv().await.expect("event received");
        match event {
            AppEvent::EmulatorsUpdate {
                success,
                avds,
                error,
            } => {
                // Empty cache → success=true (no error), empty avd list.
                assert!(success);
                assert_eq!(avds, Vec::<EmulatorAvd>::new());
                assert!(error.is_none());
            }
            other => panic!("expected EmulatorsUpdate, got {other:?}"),
        }
    }
}
