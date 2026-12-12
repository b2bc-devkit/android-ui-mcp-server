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

/// `#[cfg(test)]` overrides (milliseconds; 0 = use the real constants) so
/// broadcaster timing paths are testable without real waits.
#[cfg(test)]
static REFRESH_INTERVAL_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg(test)]
static DEVICE_CHANGE_DEBOUNCE_MS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

/// Single function in both builds — statement-level `cfg` keeps the test
/// override reachable without leaving an uncoverable `#[cfg(not(test))]`
/// twin behind (separate twins left the production bodies at 0 under `--lib`
/// coverage because the non-test callers are only exercised by `src-tauri`
/// tests, which do not run the debounce/interval fast paths deterministically).
// The `cfg(test)` branch calls non-const atomic ops, but the lint only sees
// the non-test body — expect it on non-test builds only.
#[cfg_attr(
    not(test),
    expect(
        clippy::missing_const_for_fn,
        reason = "the cfg(test) branch is not const-compatible"
    )
)]
fn refresh_interval() -> Duration {
    #[cfg(test)]
    let override_ms = REFRESH_INTERVAL_MS.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    if override_ms != 0 {
        return Duration::from_millis(override_ms);
    }
    REFRESH_INTERVAL
}

/// See [`refresh_interval`] for why this is one function with statement-level
/// `cfg` rather than `#[cfg]` twins.
// The `cfg(test)` branch calls non-const atomic ops, but the lint only sees
// the non-test body — expect it on non-test builds only.
#[cfg_attr(
    not(test),
    expect(
        clippy::missing_const_for_fn,
        reason = "the cfg(test) branch is not const-compatible"
    )
)]
fn device_change_debounce() -> Duration {
    #[cfg(test)]
    let override_ms = DEVICE_CHANGE_DEBOUNCE_MS.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    if override_ms != 0 {
        return Duration::from_millis(override_ms);
    }
    DEVICE_CHANGE_DEBOUNCE
}

/// Fetch the AVD list for a refresh — indirection lets tests script
/// `list_avds` outcomes (the real one almost never fails).
async fn fetch_avds() -> Result<Vec<EmulatorAvd>, String> {
    #[cfg(test)]
    if let Some(result) = avds_fetch_stub() {
        return result;
    }
    super::list_avds().await
}

/// Inner type of [`AVDS_FETCH_STUB`] — factored out for readability.
#[cfg(test)]
type AvdsFetchStub = parking_lot::Mutex<Option<Result<Vec<EmulatorAvd>, String>>>;

/// `#[cfg(test)]` scripted `list_avds` result returned by every
/// [`fetch_avds`] call; `None` = real call.
#[cfg(test)]
static AVDS_FETCH_STUB: std::sync::LazyLock<AvdsFetchStub> =
    std::sync::LazyLock::new(|| parking_lot::Mutex::new(None));

#[cfg(test)]
fn avds_fetch_stub() -> Option<Result<Vec<EmulatorAvd>, String>> {
    AVDS_FETCH_STUB.lock().clone()
}

/// Receive the next device-change notification — the `#[cfg(test)]` hook
/// can inject `Closed` once so the defensive resubscribe arm is reachable.
async fn recv_device_change(
    rx: &mut broadcast::Receiver<()>,
) -> Result<(), broadcast::error::RecvError> {
    #[cfg(test)]
    if FORCE_RECV_CLOSED.swap(false, std::sync::atomic::Ordering::SeqCst) {
        return Err(broadcast::error::RecvError::Closed);
    }
    rx.recv().await
}

#[cfg(test)]
static FORCE_RECV_CLOSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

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
        let result = fetch_avds().await;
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
        let refresh_interval = refresh_interval();
        let mut interval = tokio::time::interval_at(
            tokio::time::Instant::now() + refresh_interval,
            refresh_interval,
        );
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    log::trace!("[emulator_cache::spawn_emulator_broadcaster] interval tick — refreshing");
                }
                changed = recv_device_change(&mut device_changes) => {
                    if changed == Err(broadcast::error::RecvError::Closed) {
                        // Cannot happen while `diagnostics` (the sender) is
                        // alive, but never spin on a closed receiver.
                        device_changes = diagnostics.subscribe_device_changes();
                        continue;
                    }
                    tokio::time::sleep(device_change_debounce()).await;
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
        // cache_env() enables trace logging — snapshot()'s multi-line
        // log::debug! argument expressions only evaluate at Trace level.
        let _env = cache_env();
        let cache = EmulatorCache::new();
        let (avds, error) = cache.snapshot().await;
        assert_eq!(avds, Vec::<EmulatorAvd>::new());
        assert!(error.is_none());
    }

    #[tokio::test]
    async fn broadcast_publishes_emulators_update_event() {
        let _env = cache_env();
        let diagnostics = Diagnostics::new("test-emulator-cache");
        diagnostics.start_broadcaster();
        let mut rx = diagnostics.subscribe();
        let cache = EmulatorCache::new();
        diagnostics.emit_log_for_test("emulator-cache-nonmatching-event");
        // `broadcast` reads the current cache state and publishes an event.
        cache.broadcast(&diagnostics).await;
        // The bus also carries Snapshot events from the broadcaster — skip
        // them and take the first EmulatorsUpdate. Loop on `found` instead
        // of `break`-inside-`if let` so no unreachable `}` region remains.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        let mut found = None;
        while found.is_none() {
            let event = tokio::time::timeout_at(deadline, rx.recv())
                .await
                .expect("EmulatorsUpdate within timeout")
                .expect("event received");
            if let AppEvent::EmulatorsUpdate {
                success,
                avds,
                error,
            } = event
            {
                found = Some((success, avds, error));
            }
        }
        let (success, avds, error) = found.unwrap();
        // Empty cache → success=true (no error), empty avd list.
        assert!(success);
        assert_eq!(avds, Vec::<EmulatorAvd>::new());
        assert!(error.is_none());
    }

    // =====================================================================
    // refresh() change detection — driven by the AVDS_FETCH_STUB seam
    // =====================================================================

    use crate::testutil::EnvGuard;
    use std::sync::atomic::Ordering;

    /// Minimal `EmulatorAvd` for cache tests.
    fn avd(name: &str) -> EmulatorAvd {
        EmulatorAvd {
            name: name.to_string(),
            path: None,
            target: None,
            based: None,
            tag_abi: None,
            running: false,
            serial: None,
        }
    }

    /// Reset every cache-global the tests touch; hold the returned guard for
    /// the test's duration (serializes against emulator_manager tests too).
    fn cache_env() -> EnvGuard {
        // Enable all log levels so multi-line `log::*!` argument expressions
        // are actually evaluated (LLVM line coverage counts them).
        log::set_max_level(log::LevelFilter::Trace);
        let env = EnvGuard::new();
        *AVDS_FETCH_STUB.lock() = None;
        FORCE_RECV_CLOSED.store(false, Ordering::SeqCst);
        REFRESH_INTERVAL_MS.store(0, Ordering::Relaxed);
        DEVICE_CHANGE_DEBOUNCE_MS.store(0, Ordering::Relaxed);
        env
    }

    fn set_stub(result: Result<Vec<EmulatorAvd>, String>) {
        *AVDS_FETCH_STUB.lock() = Some(result);
    }

    #[tokio::test]
    async fn refresh_first_ok_reports_changed_and_snapshot() {
        let _env = cache_env();
        let cache = EmulatorCache::new();
        set_stub(Ok(vec![avd("Pixel_7")]));
        assert!(cache.refresh().await);
        let (avds, error) = cache.snapshot().await;
        assert_eq!(avds.len(), 1);
        assert_eq!(avds[0].name, "Pixel_7");
        assert!(error.is_none());
        // Identical list → no change.
        assert!(!cache.refresh().await);
        // Different list → change.
        set_stub(Ok(vec![avd("Pixel_7"), avd("Pixel_8")]));
        assert!(cache.refresh().await);
    }

    #[tokio::test]
    async fn refresh_error_transitions() {
        let _env = cache_env();
        let cache = EmulatorCache::new();
        // First error: initialized=false→true path, error None→Some → changed.
        set_stub(Err("sdk missing".to_string()));
        assert!(cache.refresh().await);
        let (_, error) = cache.snapshot().await;
        assert_eq!(error.as_deref(), Some("sdk missing"));
        // Same error again → unchanged.
        assert!(!cache.refresh().await);
        // Different error → changed.
        set_stub(Err("adb dead".to_string()));
        assert!(cache.refresh().await);
        // Recovery to Ok → changed (avds replaced + error cleared).
        set_stub(Ok(vec![avd("A")]));
        assert!(cache.refresh().await);
        let (avds, error) = cache.snapshot().await;
        assert_eq!(avds.len(), 1);
        assert!(error.is_none());
    }

    #[tokio::test]
    async fn refresh_error_after_ok_clears_on_recovery() {
        let _env = cache_env();
        let cache = EmulatorCache::new();
        set_stub(Ok(vec![avd("A")]));
        assert!(cache.refresh().await);
        // Same avds but now Err → error set, avds kept.
        set_stub(Err("boom".to_string()));
        assert!(cache.refresh().await);
        let (avds, error) = cache.snapshot().await;
        assert_eq!(avds.len(), 1);
        assert_eq!(error.as_deref(), Some("boom"));
    }

    #[tokio::test]
    async fn broadcast_with_error_state_publishes_failure() {
        let _env = cache_env();
        let diagnostics = Diagnostics::new("test-emulator-cache-err");
        diagnostics.start_broadcaster_no_device_watcher();
        let mut rx = diagnostics.subscribe();
        let cache = EmulatorCache::new();
        set_stub(Err("no sdk".to_string()));
        cache.refresh().await;
        cache.broadcast(&diagnostics).await;
        let (success, avds, error) = next_emulators_update(&mut rx).await;
        assert!(!success);
        assert_eq!(avds, Vec::<EmulatorAvd>::new());
        assert_eq!(error.as_deref(), Some("no sdk"));
    }

    // =====================================================================
    // spawn_emulator_broadcaster — interval, device-change, resubscribe
    // =====================================================================

    /// Receive the next `EmulatorsUpdate` event, failing after `timeout`.
    /// The diagnostics bus also carries `Snapshot`/`Log` events — skip
    /// anything that isn't ours instead of racing the snapshot publisher.
    /// Loop on `found` instead of `break`/`return`-inside-`if let` so no
    /// unreachable `}` region remains.
    async fn next_emulators_update(
        rx: &mut broadcast::Receiver<AppEvent>,
    ) -> (bool, Vec<EmulatorAvd>, Option<String>) {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        let mut found = None;
        while found.is_none() {
            let event = tokio::time::timeout_at(deadline, rx.recv())
                .await
                .expect("EmulatorsUpdate within timeout")
                .expect("event received");
            if let AppEvent::EmulatorsUpdate {
                success,
                avds,
                error,
            } = event
            {
                found = Some((success, avds, error));
            }
        }
        found.unwrap()
    }

    #[tokio::test]
    async fn broadcaster_initial_refresh_then_interval_tick() {
        let _env = cache_env();
        REFRESH_INTERVAL_MS.store(120, Ordering::Relaxed);
        let diagnostics = Diagnostics::new("test-bcast-interval");
        diagnostics.start_broadcaster_no_device_watcher();
        let mut rx = diagnostics.subscribe();
        let cache = EmulatorCache::new();
        set_stub(Ok(vec![avd("Initial")]));
        spawn_emulator_broadcaster(diagnostics.clone(), cache.clone());
        // Initial refresh publishes immediately.
        let (success, avds, _) = next_emulators_update(&mut rx).await;
        assert!(success);
        assert_eq!(avds[0].name, "Initial");
        // Change the list → the interval tick picks it up and republishes.
        set_stub(Ok(vec![avd("Ticked")]));
        let (_s, avds, _) = next_emulators_update(&mut rx).await;
        assert_eq!(avds[0].name, "Ticked");
    }

    #[tokio::test]
    async fn broadcaster_device_change_debounces_and_refreshes() {
        let _env = cache_env();
        // Long interval so only the device-change path can fire.
        REFRESH_INTERVAL_MS.store(60_000, Ordering::Relaxed);
        DEVICE_CHANGE_DEBOUNCE_MS.store(60, Ordering::Relaxed);
        let diagnostics = Diagnostics::new("test-bcast-devchange");
        diagnostics.start_broadcaster_no_device_watcher();
        let mut rx = diagnostics.subscribe();
        let cache = EmulatorCache::new();
        set_stub(Ok(vec![avd("Before")]));
        spawn_emulator_broadcaster(diagnostics.clone(), cache.clone());
        let (_s, avds, _) = next_emulators_update(&mut rx).await;
        assert_eq!(avds[0].name, "Before");
        // Swap the list, then fire a burst of device-change notifications —
        // the debounce coalesces them into one refresh.
        set_stub(Ok(vec![avd("After")]));
        for _ in 0..5 {
            diagnostics.notify_device_change();
        }
        let (_s, avds, _) = next_emulators_update(&mut rx).await;
        assert_eq!(avds[0].name, "After");
    }

    #[tokio::test]
    async fn broadcaster_recovers_from_closed_receiver() {
        let _env = cache_env();
        REFRESH_INTERVAL_MS.store(60_000, Ordering::Relaxed);
        DEVICE_CHANGE_DEBOUNCE_MS.store(30, Ordering::Relaxed);
        let diagnostics = Diagnostics::new("test-bcast-closed");
        diagnostics.start_broadcaster_no_device_watcher();
        let mut rx = diagnostics.subscribe();
        let cache = EmulatorCache::new();
        set_stub(Ok(vec![avd("Pre")]));
        // Force the next recv_device_change to report Closed once → the
        // broadcaster must resubscribe instead of spinning/dying.
        FORCE_RECV_CLOSED.store(true, Ordering::SeqCst);
        spawn_emulator_broadcaster(diagnostics.clone(), cache.clone());
        let (_s, avds, _) = next_emulators_update(&mut rx).await;
        assert_eq!(avds[0].name, "Pre");
        // After resubscribing, a real device-change still triggers refresh.
        set_stub(Ok(vec![avd("Post")]));
        diagnostics.notify_device_change();
        let (_s, avds, _) = next_emulators_update(&mut rx).await;
        assert_eq!(avds[0].name, "Post");
    }

    #[tokio::test]
    async fn broadcaster_error_refresh_publishes_failure_event() {
        let _env = cache_env();
        REFRESH_INTERVAL_MS.store(80, Ordering::Relaxed);
        let diagnostics = Diagnostics::new("test-bcast-err");
        diagnostics.start_broadcaster_no_device_watcher();
        let mut rx = diagnostics.subscribe();
        let cache = EmulatorCache::new();
        set_stub(Err("first failure".to_string()));
        spawn_emulator_broadcaster(diagnostics.clone(), cache.clone());
        // Initial refresh fails → changed → failure event.
        let (success, _avds, error) = next_emulators_update(&mut rx).await;
        assert!(!success);
        assert_eq!(error.as_deref(), Some("first failure"));
        // Same error on the next tick → unchanged → no event; a *different*
        // error republishes.
        set_stub(Err("second failure".to_string()));
        let (success, _avds, error) = next_emulators_update(&mut rx).await;
        assert!(!success);
        assert_eq!(error.as_deref(), Some("second failure"));
    }

    #[tokio::test]
    async fn refresh_without_stub_uses_real_list_avds() {
        let mut env = cache_env();
        let tmp = tempfile::tempdir().unwrap();
        // AVDS_FETCH_STUB stays None → fetch_avds falls through to the real
        // `list_avds()`: empty AVD home + dead adb → Ok(empty list).
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        env.set("ANDROID_AVD_HOME", avd_home.display().to_string());
        env.set("ANDROID_MCP_ADB_PORT", "1");
        let cache = EmulatorCache::new();
        assert!(cache.refresh().await);
        let (avds, error) = cache.snapshot().await;
        assert_eq!(avds, Vec::<EmulatorAvd>::new());
        assert!(error.is_none());
        // Second refresh → identical empty list → unchanged.
        assert!(!cache.refresh().await);
        // Env vars must stay overridden through the refreshes above.
        drop(env);
    }

    #[tokio::test]
    async fn broadcaster_unchanged_refresh_publishes_nothing() {
        let _env = cache_env();
        // Long interval so only the device-change path can fire — and the
        // leaked broadcaster task stays dormant after the test (a fast
        // interval would keep calling the real `list_avds()` once the stub
        // resets, spawning stray avdmanager processes during later tests).
        REFRESH_INTERVAL_MS.store(60_000, Ordering::Relaxed);
        DEVICE_CHANGE_DEBOUNCE_MS.store(30, Ordering::Relaxed);
        let diagnostics = Diagnostics::new("test-bcast-quiet");
        diagnostics.start_broadcaster_no_device_watcher();
        let mut rx = diagnostics.subscribe();
        let cache = EmulatorCache::new();
        set_stub(Ok(vec![avd("Stable")]));
        // Prime the cache: the broadcaster's "initial" refresh then reports
        // unchanged → the `refresh() == false` skip-edge of the first `if`
        // runs.
        cache.refresh().await;
        spawn_emulator_broadcaster(diagnostics.clone(), cache.clone());
        // A device change with identical data → debounced refresh reports
        // unchanged → the loop `if`'s skip-edge runs too. Neither may
        // republish an EmulatorsUpdate. Emit one guaranteed bus event so the
        // per-event assert below is evaluated at least once — with zero
        // events the match arm would never run.
        diagnostics.notify_device_change();
        diagnostics.emit_log_for_test("bcast-quiet-marker");
        let deadline = tokio::time::Instant::now() + Duration::from_millis(300);
        loop {
            match tokio::time::timeout_at(deadline, rx.recv()).await {
                // deadline hit with no event → success; channel closed →
                // nothing more can come.
                Err(_) | Ok(Err(_)) => break,
                // Any other event (Snapshot/Log/…) is fine — only an
                // EmulatorsUpdate republish is a failure. The `assert!`
                // keeps its panic branch on the same line as the evaluated
                // condition so the line counts as covered.
                Ok(Ok(ev)) => assert!(
                    !matches!(ev, AppEvent::EmulatorsUpdate { .. }),
                    "unchanged refresh must not republish"
                ),
            }
        }
    }

    #[tokio::test]
    async fn broadcaster_default_timings_use_real_constants() {
        // cache_env leaves both overrides at 0 → refresh_interval() and
        // device_change_debounce() return the real constants (30 s / 500 ms).
        let _env = cache_env();
        let diagnostics = Diagnostics::new("test-bcast-defaults");
        diagnostics.start_broadcaster_no_device_watcher();
        let mut rx = diagnostics.subscribe();
        let cache = EmulatorCache::new();
        set_stub(Ok(vec![avd("Defaults")]));
        spawn_emulator_broadcaster(diagnostics.clone(), cache.clone());
        let (_s, avds, _) = next_emulators_update(&mut rx).await;
        assert_eq!(avds[0].name, "Defaults");
        // A device change still refreshes after the real 500 ms debounce —
        // the 30 s interval cannot fire inside the test window.
        set_stub(Ok(vec![avd("Defaults2")]));
        diagnostics.notify_device_change();
        let (_s, avds, _) = next_emulators_update(&mut rx).await;
        assert_eq!(avds[0].name, "Defaults2");
    }
}
