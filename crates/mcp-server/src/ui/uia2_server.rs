//! Persistent Appium UiAutomator2 server, one per connected device.
//!
//! Once a device reaches the ADB `device` state, a background worker installs
//! the server APKs (cached under `~/.android-mcp-server/`), starts the
//! instrumentation, forwards a local port to device port 6790 and opens a
//! session. `UiAutomatorBridge::dump_ui` then reads the hierarchy via
//! `GET /session/:id/source` instead of running `uiautomator dump` per call.

use crate::adb::AdbManager;
use crate::ui::uia2_http;
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Bundled Appium UiAutomator2 server release.
pub const UIA2_SERVER_VERSION: &str = "10.6.6";
/// Package id of the server APK.
pub const SERVER_PACKAGE: &str = "io.appium.uiautomator2.server";
/// Package id of the instrumentation (androidTest) APK.
pub const TEST_PACKAGE: &str = "io.appium.uiautomator2.server.test";
const INSTRUMENTATION: &str =
    "io.appium.uiautomator2.server.test/androidx.test.runner.AndroidJUnitRunner";
/// Port the server listens on inside the device.
pub const DEVICE_PORT: u16 = 6790;
/// Set to any value to disable the persistent server (shell dump only).
pub const DISABLE_ENV: &str = "ANDROID_MCP_DISABLE_UIAUTOMATOR_SERVER";

const REMOTE_APK_DIR: &str = "/data/local/tmp";
#[cfg(not(test))]
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
/// Test builds shrink startup/boot waits so timeout paths are exercisable
/// in seconds instead of minutes.
#[cfg(test)]
const STARTUP_TIMEOUT: Duration = Duration::from_secs(3);
const HEALTH_INTERVAL: Duration = Duration::from_secs(30);
/// How often a healthy server gets the deep `/source` wedge probe. The
/// probe dumps the entire accessibility tree on the device — far more
/// expensive than `/status` — so between probes a `Running` entry is only
/// checked with `forward` + `/status`. A failing UI tool call marks the
/// entry `Error` via `mark_failed` and forces a full recheck anyway.
const SOURCE_PROBE_INTERVAL: Duration = Duration::from_secs(300);
const STATUS_TIMEOUT: Duration = Duration::from_secs(2);
const SOURCE_TIMEOUT: Duration = Duration::from_secs(30);
const BASE_BACKOFF: Duration = Duration::from_secs(5);
const MAX_BACKOFF: Duration = Duration::from_secs(300);
/// Max time to wait for `sys.boot_completed=1` once a device reaches the
/// `device` state — emulators report `device` as soon as adbd is up, long
/// before the package/activity services exist (`pm`/`am` fail with
/// "Can't find service: package" until then).
#[cfg(not(test))]
const BOOT_READY_TIMEOUT: Duration = Duration::from_secs(120);
#[cfg(test)]
const BOOT_READY_TIMEOUT: Duration = Duration::from_secs(3);
const BOOT_READY_POLL: Duration = Duration::from_secs(1);

/// Test hook: makes the next [`spawn_worker_thread`] call report an error
/// once. OS thread-spawn failures are otherwise unreachable in tests, so
/// the `Err` arms of `restart`/`spawn_worker`/`start_instrumentation` need
/// this seam.
#[cfg(test)]
static SPAWN_FAIL_NEXT: AtomicBool = AtomicBool::new(false);

/// Arm the [`spawn_worker_thread`] failure for the next call.
#[cfg(test)]
pub(crate) fn fail_next_thread_spawn() {
    SPAWN_FAIL_NEXT.store(true, Ordering::SeqCst);
}

#[cfg(test)]
static SPAWN_FAIL_SIDE_EFFECT: Mutex<Option<Box<dyn FnOnce() + Send>>> = Mutex::new(None);

#[cfg(test)]
static REMOVE_ENTRY_BEFORE_FORWARD_RECORD: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[cfg(test)]
fn fail_next_thread_spawn_with(side_effect: impl FnOnce() + Send + 'static) {
    *SPAWN_FAIL_SIDE_EFFECT.lock() = Some(Box::new(side_effect));
    fail_next_thread_spawn();
}

/// Spawn a named worker thread; under `cfg(test)` honours
/// [`SPAWN_FAIL_NEXT`] to simulate an OS spawn failure.
fn spawn_worker_thread(
    name: String,
    f: impl FnOnce() + Send + 'static,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    #[cfg(test)]
    if SPAWN_FAIL_NEXT.swap(false, Ordering::SeqCst) {
        let side_effect = SPAWN_FAIL_SIDE_EFFECT.lock().take();
        if let Some(side_effect) = side_effect {
            side_effect();
        }
        return Err(std::io::Error::other("test-injected thread spawn failure"));
    }
    std::thread::Builder::new().name(name).spawn(f)
}

/// Lifecycle state of a device's UiAutomator2 server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UiAutomatorState {
    /// Server not running.
    Stopped,
    /// Server APK being installed.
    Installing,
    /// Instrumentation starting.
    Starting,
    /// Server running and healthy.
    Running,
    /// Last start attempt failed.
    Error,
    /// Feature disabled at runtime.
    Disabled,
}

/// Status published to the UI for one device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiAutomatorStatus {
    /// Current lifecycle state.
    pub state: UiAutomatorState,
    /// Server build version, if running.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Local port the server is reachable on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_port: Option<u16>,
    /// Human-readable status message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl UiAutomatorStatus {
    const fn new(state: UiAutomatorState) -> Self {
        Self {
            state,
            version: None,
            local_port: None,
            message: None,
        }
    }
}

#[derive(Debug)]
struct Entry {
    status: UiAutomatorStatus,
    port: Option<u16>,
    session_id: Option<String>,
    busy: bool,
    failures: u32,
    next_attempt: Instant,
    last_check: Instant,
    /// When the deep `/source` wedge probe last ran (and passed). `None`
    /// means the server has never been deep-probed.
    last_source_probe: Option<Instant>,
}

impl Entry {
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "single feature-toggle flag mirrors UiAutomatorServers::new"
    )]
    fn new(enabled: bool) -> Self {
        let now = Instant::now();
        Self {
            status: UiAutomatorStatus::new(if enabled {
                UiAutomatorState::Stopped
            } else {
                UiAutomatorState::Disabled
            }),
            port: None,
            session_id: None,
            busy: false,
            failures: 0,
            next_attempt: now,
            last_check: now,
            last_source_probe: None,
        }
    }
}

#[derive(Debug)]
struct Ready {
    port: u16,
    session_id: String,
    version: String,
}

/// Registry of per-device UiAutomator2 servers.
#[derive(Debug)]
pub struct UiAutomatorServers {
    entries: Mutex<HashMap<String, Entry>>,
    changed: tokio::sync::Notify,
    /// Runtime toggle — starts as the `DISABLE_ENV` value but can be flipped
    /// from the UI at runtime.
    enabled: AtomicBool,
}

static GLOBAL: LazyLock<UiAutomatorServers> =
    LazyLock::new(|| UiAutomatorServers::new(std::env::var_os(DISABLE_ENV).is_none()));

/// Process-wide server registry.
pub fn servers() -> &'static UiAutomatorServers {
    &GLOBAL
}

/// Retry delay after `failures` consecutive failed start attempts.
pub fn backoff(failures: u32) -> Duration {
    let exp = failures.saturating_sub(1).min(16);
    BASE_BACKOFF.saturating_mul(1 << exp).min(MAX_BACKOFF)
}

impl UiAutomatorServers {
    /// Create a new `UiAutomatorServers` registry.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "runtime feature toggle � a dedicated enum would obscure the boolean semantics"
    )]
    pub fn new(enabled: bool) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            changed: tokio::sync::Notify::new(),
            enabled: AtomicBool::new(enabled),
        }
    }

    /// Fires whenever any device status changes.
    pub const fn changed(&self) -> &tokio::sync::Notify {
        &self.changed
    }

    /// Whether the persistent server feature is currently enabled.
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    /// Current status for `serial`, if the device is tracked.
    pub fn status(&self, serial: &str) -> Option<UiAutomatorStatus> {
        self.entries.lock().get(serial).map(|e| e.status.clone())
    }

    /// Flip the runtime toggle. Disabling marks every tracked device
    /// `Disabled` and tears down its instrumentation + forward in the
    /// background; enabling resets `Disabled` entries so the next reconcile
    /// brings them up.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "runtime feature toggle � a dedicated enum would obscure the boolean semantics"
    )]
    pub fn set_enabled(&'static self, enabled: bool) {
        if self.enabled.swap(enabled, Ordering::SeqCst) == enabled {
            return;
        }
        log::info!(
            "[UIA2] feature {}",
            if enabled { "enabled" } else { "disabled" }
        );
        if enabled {
            {
                let mut entries = self.entries.lock();
                for entry in entries.values_mut() {
                    if entry.status.state == UiAutomatorState::Disabled {
                        entry.status = UiAutomatorStatus::new(UiAutomatorState::Stopped);
                        entry.failures = 0;
                        entry.next_attempt = Instant::now();
                    }
                }
            }
            self.changed.notify_one();
        } else {
            let devices: Vec<(String, Option<u16>)> = {
                let mut entries = self.entries.lock();
                for entry in entries.values_mut() {
                    entry.status = UiAutomatorStatus::new(UiAutomatorState::Disabled);
                    entry.session_id = None;
                }
                entries
                    .iter()
                    .map(|(serial, entry)| (serial.clone(), entry.port))
                    .collect()
            };
            self.changed.notify_one();
            // Tear down servers off the caller's thread — `am force-stop`
            // and `forward --remove` are blocking shell calls.
            let _ = std::thread::Builder::new()
                .name("uia2-disable".to_string())
                .spawn(move || {
                    if let Ok(adb) = AdbManager::new() {
                        for (serial, port) in devices {
                            stop_device_server(&adb, &serial, port);
                        }
                    }
                });
        }
    }

    /// Force a restart of one device's server: stop the instrumentation,
    /// release the port forward, then bring it back up immediately.
    /// `Err` when the feature is disabled, the device is not tracked, or a
    /// worker is already busy for it.
    /// Force a restart of one device's server: stop the instrumentation,
    /// release the port forward, then bring it back up immediately.
    ///
    /// # Errors
    ///
    /// Returns an error when the feature is disabled, the device is not
    /// tracked, or a worker is already busy for it.
    /// Ensure the server for `serial` is running, starting it on demand when
    /// the feature is enabled. Unlike the periodic reconcile — which can be
    /// seconds away, or minutes when backoff escalated — an explicit caller
    /// (for example a clipboard write, which has no honest fallback) needs
    /// the server now: this resets the backoff, kicks a worker when none is
    /// in flight and blocks until a usable session exists or `timeout`
    /// elapses. Returns `false` when the feature is disabled or the server
    /// did not come up in time.
    pub fn ensure_running_blocking(&'static self, serial: &str, timeout: Duration) -> bool {
        if !self.is_enabled() {
            return false;
        }
        if self.running_session(Some(serial)).is_some() {
            return true;
        }
        // Unit tests cannot meaningfully wait for real instrumentation
        // startup — the fast path above stays honest, the blocking start is
        // covered end-to-end by the device suite instead.
        if cfg!(test) {
            return false;
        }
        let mut kick = false;
        {
            let mut entries = self.entries.lock();
            let entry = entries
                .entry(serial.to_string())
                .or_insert_with(|| Entry::new(true));
            if !entry.busy {
                entry.busy = true;
                entry.failures = 0;
                entry.next_attempt = Instant::now();
                kick = true;
            }
            drop(entries);
        }
        if kick {
            let worker_serial = serial.to_string();
            let spawned = spawn_worker_thread(format!("uia2-ensure-{serial}"), move || {
                self.run_worker(&worker_serial);
            });
            if spawned.is_err() {
                if let Some(entry) = self.entries.lock().get_mut(serial) {
                    entry.busy = false;
                }
                return false;
            }
        }
        // Instrumentation startup means APK install + boot, which is slow on
        // a cold emulator — poll at a shallow interval until the deadline.
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if self.running_session(Some(serial)).is_some() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        self.running_session(Some(serial)).is_some()
    }

    /// Force a restart of one device's server: stop the instrumentation,
    /// release the port forward, then bring it back up immediately.
    ///
    /// # Errors
    ///
    /// Returns an error when the feature is disabled, the device is not
    /// tracked, or a worker is already busy for it.
    pub fn restart(&'static self, serial: &str) -> Result<(), String> {
        if !self.is_enabled() {
            return Err("UiAutomator server is disabled".to_string());
        }
        {
            let mut entries = self.entries.lock();
            let Some(entry) = entries.get_mut(serial) else {
                return Err(format!("device {serial} is not tracked"));
            };
            if entry.busy {
                return Err(format!("server for {serial} is busy"));
            }
            entry.busy = true;
            entry.failures = 0;
            entry.session_id = None;
            entry.next_attempt = Instant::now();
            entry.status = UiAutomatorStatus::new(UiAutomatorState::Starting);
            drop(entries);
        }
        self.changed.notify_one();
        let worker_serial = serial.to_string();
        let spawned = spawn_worker_thread(format!("uia2-restart-{serial}"), move || {
            self.restart_worker(&worker_serial);
        });
        if let Err(e) = spawned {
            log::warn!("[UIA2] failed to spawn restart worker for {serial}: {e}");
            if let Some(entry) = self.entries.lock().get_mut(serial) {
                entry.busy = false;
            }
            return Err(format!("failed to spawn restart worker: {e}"));
        }
        Ok(())
    }

    /// Stop every tracked device server: force-stop the on-device
    /// instrumentation and release the `adb forward` rules. Best-effort —
    /// called during app shutdown, errors are only logged.
    pub fn stop_all(&self) {
        let devices: Vec<(String, Option<u16>)> = self
            .entries
            .lock()
            .iter()
            .map(|(serial, entry)| (serial.clone(), entry.port))
            .collect();
        if devices.is_empty() {
            return;
        }
        let Ok(adb) = AdbManager::new() else {
            return;
        };
        for (serial, port) in devices {
            stop_device_server(&adb, &serial, port);
        }
    }

    /// Sync tracked devices with the online (`device` state) serials: drop
    /// vanished devices (releasing their forwards and stopping the
    /// instrumentation when still reachable), and start/health-check
    /// servers that are due.
    pub fn reconcile(&'static self, online: &[String]) {
        let now = Instant::now();
        let mut due = Vec::new();
        let mut changed = false;
        let mut removed: Vec<(String, Option<u16>)> = Vec::new();
        {
            let mut entries = self.entries.lock();
            entries.retain(|serial, entry| {
                if online.contains(serial) {
                    true
                } else {
                    removed.push((serial.clone(), entry.port));
                    changed = true;
                    false
                }
            });
            for serial in online {
                let entry = entries.entry(serial.clone()).or_insert_with(|| {
                    changed = true;
                    Entry::new(self.is_enabled())
                });
                if !self.is_enabled() || entry.busy {
                    continue;
                }
                let is_due = if entry.status.state == UiAutomatorState::Running {
                    now.duration_since(entry.last_check) >= HEALTH_INTERVAL
                } else {
                    // `Entry::new` above stamps `next_attempt` with a later
                    // instant than `now` — use a fresh Instant so brand-new
                    // entries (Stopped) are due immediately.
                    Instant::now() >= entry.next_attempt
                };
                if is_due {
                    entry.busy = true;
                    due.push(serial.clone());
                }
            }
            drop(entries);
        }
        if changed {
            self.changed.notify_one();
        }
        if !removed.is_empty() {
            let _ = std::thread::Builder::new()
                .name("uia2-cleanup".to_string())
                .spawn(move || {
                    if let Ok(adb) = AdbManager::new() {
                        for (serial, port) in removed {
                            stop_device_server(&adb, &serial, port);
                        }
                    }
                });
        }
        for serial in due {
            self.spawn_worker(serial);
        }
    }

    fn spawn_worker(&'static self, serial: String) {
        let name = format!("uia2-{serial}");
        let worker_serial = serial.clone();
        let spawned = spawn_worker_thread(name, move || self.run_worker(&worker_serial));
        if let Err(e) = spawned {
            log::warn!("[UIA2] failed to spawn worker for {serial}: {e}");
            if let Some(entry) = self.entries.lock().get_mut(&serial) {
                entry.busy = false;
            }
        }
    }

    fn run_worker(&self, serial: &str) {
        let result = self.ensure_running(serial);
        self.finish_worker(serial, result);
    }

    /// Restart path: tear the old server down (instrumentation + forward),
    /// then bring it back up through the normal `ensure_running` flow.
    fn restart_worker(&self, serial: &str) {
        let port = self.entries.lock().get(serial).and_then(|entry| entry.port);
        if let Ok(adb) = AdbManager::new() {
            stop_device_server(&adb, serial, port);
        }
        self.finish_worker(serial, self.ensure_running(serial));
    }

    /// Write a finished worker's result back into the entry and publish the
    /// status change. When the feature was disabled while the worker ran,
    /// whatever it started is torn down and the entry stays `Disabled`.
    fn finish_worker(&self, serial: &str, result: Result<Ready, String>) {
        let now = Instant::now();
        let mut entries = self.entries.lock();
        let Some(entry) = entries.get_mut(serial) else {
            return;
        };
        entry.busy = false;
        entry.last_check = now;
        let previous = entry.status.clone();
        if !self.is_enabled() {
            let port = entry.port;
            entry.session_id = None;
            entry.status = UiAutomatorStatus::new(UiAutomatorState::Disabled);
            let changed = entry.status != previous;
            drop(entries);
            if changed {
                self.changed.notify_one();
            }
            if result.is_ok()
                && let Ok(adb) = AdbManager::new()
            {
                stop_device_server(&adb, serial, port);
            }
            return;
        }
        match result {
            Ok(ready) => {
                entry.failures = 0;
                entry.port = Some(ready.port);
                entry.session_id = Some(ready.session_id);
                entry.status = UiAutomatorStatus {
                    state: UiAutomatorState::Running,
                    version: Some(ready.version),
                    local_port: Some(ready.port),
                    message: None,
                };
                if previous.state != UiAutomatorState::Running {
                    log::info!(
                        "[UIA2] {serial}: server running on 127.0.0.1:{}",
                        ready.port
                    );
                }
            }
            Err(message) => {
                entry.failures = entry.failures.saturating_add(1);
                entry.session_id = None;
                let delay = backoff(entry.failures);
                entry.next_attempt = now + delay;
                log::warn!(
                    "[UIA2] {serial}: {message} (attempt {}, retry in {}s)",
                    entry.failures,
                    delay.as_secs()
                );
                entry.status = UiAutomatorStatus {
                    state: UiAutomatorState::Error,
                    version: None,
                    local_port: entry.port,
                    message: Some(message),
                };
            }
        }
        let changed = entry.status != previous;
        drop(entries);
        if changed {
            self.changed.notify_one();
        }
    }

    fn set_state(&self, serial: &str, state: UiAutomatorState, port: Option<u16>) {
        let changed = self.entries.lock().get_mut(serial).is_some_and(|entry| {
            let next = UiAutomatorStatus {
                state,
                version: None,
                local_port: port,
                message: None,
            };
            let changed = entry.status != next;
            entry.status = next;
            changed
        });
        if changed {
            self.changed.notify_one();
        }
    }

    /// Bring the server up (or confirm it is healthy) for `serial`.
    fn ensure_running(&self, serial: &str) -> Result<Ready, String> {
        let (port, session_id, was_running, source_probe_due) = self
            .entries
            .lock()
            .get(serial)
            .map(|e| {
                (
                    e.port,
                    e.session_id.clone(),
                    e.status.state == UiAutomatorState::Running,
                    e.last_source_probe
                        .is_none_or(|t| t.elapsed() >= SOURCE_PROBE_INTERVAL),
                )
            })
            .unwrap_or_default();
        let adb = AdbManager::new()?;
        // ADB reports state `device` long before `pm`/`am` services exist on
        // a booting emulator — wait for boot completion so the provisioning
        // below doesn't race Android's service startup. Skipped when the
        // server was already running: boot completion cannot revert while
        // the device stays in `device` state.
        if !was_running {
            wait_for_boot(&adb, serial, &|| self.entries.lock().contains_key(serial))?;
        }
        // `entry.port` is only recorded after a successful forward, so a
        // remembered port means the adb forward rule most likely still
        // exists: probe `/status` first and pay an `adb forward` round-trip
        // only when the server can't be reached (lost rule after an adb
        // server restart or a device reconnect). A fresh port has no rule
        // yet — skip a probe that could only stall for STATUS_TIMEOUT.
        let have_forward = port.is_some();
        let port = match port {
            Some(p) => p,
            None => free_local_port()?,
        };
        let mut version = if have_forward {
            log::debug!("[UIA2] {serial}: probing /status on 127.0.0.1:{port}");
            probe_status(serial, port)
        } else {
            None
        };
        if version.is_none() {
            log::debug!("[UIA2] {serial}: forwarding local port {port}");
            forward(&adb, serial, port)?;
            // Record the port as soon as the forward exists so an Error
            // status still shows it and `stop_device_server` can release
            // the rule.
            #[cfg(test)]
            {
                let remove = {
                    let mut hooks = REMOVE_ENTRY_BEFORE_FORWARD_RECORD.lock();
                    hooks
                        .iter()
                        .position(|hook_serial| hook_serial == serial)
                        .map(|index| hooks.remove(index))
                        .is_some()
                };
                if remove {
                    self.entries.lock().remove(serial);
                }
            }
            if let Some(entry) = self.entries.lock().get_mut(serial) {
                entry.port = Some(port);
            }
            log::debug!("[UIA2] {serial}: probing /status on 127.0.0.1:{port}");
            version = probe_status(serial, port);
        }

        // Already running (e.g. left over from a previous app run): reuse it.
        if let Some(version) = version {
            let reused = session_id.or_else(|| {
                create_session_retry(port)
                    .inspect_err(|e| {
                        log::debug!("[UIA2] {serial}: session create failed: {e}");
                    })
                    .ok()
            });
            // `/status` + session are not enough: a shell `uiautomator dump`
            // wedges the server's `UiAutomation` — sessions still open but
            // `/source` times out forever. The probe itself dumps the full
            // accessibility tree on the device, so a server that was healthy
            // is only deep-probed every SOURCE_PROBE_INTERVAL; a real tool
            // failure marks the entry Error via `mark_failed` and forces a
            // full recheck regardless.
            let healthy = match &reused {
                Some(_) if was_running && !source_probe_due => true,
                Some(id) => {
                    log::debug!("[UIA2] {serial}: deep source probe on session {id}");
                    let started = Instant::now();
                    let ok = source_works(port, id);
                    log::debug!(
                        "[UIA2] {serial}: source probe {} in {:?}",
                        if ok { "passed" } else { "failed" },
                        started.elapsed()
                    );
                    ok
                }
                None => false,
            };
            let stale_reason = if reused.is_none() {
                "session create failed"
            } else {
                "source probe failed"
            };
            if let (Some(session_id), true) = (reused, healthy) {
                if (!was_running || source_probe_due)
                    && let Some(entry) = self.entries.lock().get_mut(serial)
                {
                    entry.last_source_probe = Some(Instant::now());
                }
                return Ok(Ready {
                    port,
                    session_id,
                    version,
                });
            }
            // A broken leftover server: kill it and fall through to a fresh
            // start.
            log::info!("[UIA2] {serial}: stale server ({stale_reason}) — restarting it");
            stop_device_server(&adb, serial, None);
        }

        install_if_needed(&adb, serial, &mut || {
            self.set_state(serial, UiAutomatorState::Installing, Some(port));
        })?;
        self.set_state(serial, UiAutomatorState::Starting, Some(port));
        log::debug!("[UIA2] {serial}: starting instrumentation");
        start_instrumentation(&adb, serial)?;
        let version = wait_ready(port, &|| self.entries.lock().contains_key(serial))?;
        let session_id = create_session_retry(port)?;
        Ok(Ready {
            port,
            session_id,
            version,
        })
    }

    /// Fetch the UI hierarchy XML from the running server, or `None` when no
    /// server is ready for the target device (callers fall back to the shell
    /// `uiautomator dump`). With `serial == None` the single tracked device
    /// is used.
    pub fn page_source(&self, serial: Option<&str>) -> Option<String> {
        self.session_call(serial, fetch_source)
    }

    /// Tap at viewport coordinates via `POST /session/:id/actions` (W3C
    /// pointer events). `None` when no server is running — callers fall
    /// back to `input tap`.
    pub fn tap(&self, serial: Option<&str>, x: i32, y: i32) -> Option<()> {
        self.session_call(serial, |port, session| {
            post_actions(port, session, &touch_actions(x, y, x, y, 0))
        })
    }

    /// Swipe via `POST /session/:id/actions`: pointer down at `(x1, y1)`,
    /// move to `(x2, y2)` over `duration_ms`, pointer up.
    pub fn swipe(
        &self,
        serial: Option<&str>,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        duration_ms: u32,
    ) -> Option<()> {
        self.session_call(serial, |port, session| {
            post_actions(
                port,
                session,
                &touch_actions(x1, y1, x2, y2, u64::from(duration_ms)),
            )
        })
    }

    /// `GET /session/:id/screenshot` — PNG bytes, base64-decoded.
    /// `None` when no server is running (callers use `screencap`).
    pub fn screenshot(&self, serial: Option<&str>) -> Option<Vec<u8>> {
        self.session_call(serial, fetch_screenshot)
    }

    /// `POST /session/:id/appium/device/set_clipboard` — write the device
    /// clipboard. Clipboard writes are unrestricted on every API level, so
    /// this always works while the server runs. `Some(())` when written,
    /// `None` when no server is running or the write failed — callers use
    /// their own fallback then.
    pub fn set_clipboard(&self, serial: Option<&str>, text: &str) -> Option<()> {
        self.session_call(serial, |port, session| {
            post_set_clipboard(port, session, text)
        })
    }

    /// Pick `(serial, port, session_id)` of the running entry for `serial`
    /// (or the single tracked device when `serial` is `None`).
    fn running_session(&self, serial: Option<&str>) -> Option<(String, u16, String)> {
        let entries = self.entries.lock();
        let (serial, entry) = match serial {
            Some(s) => (s.to_string(), entries.get(s)?),
            None if entries.len() == 1 => {
                let (s, e) = entries.iter().next()?;
                (s.clone(), e)
            }
            None => return None,
        };
        if entry.status.state != UiAutomatorState::Running {
            return None;
        }
        let out = (serial, entry.port?, entry.session_id.clone()?);
        drop(entries);
        Some(out)
    }

    /// Run `op(port, session_id)` against the running server. An expired
    /// session is recreated once and retried; other failures mark the entry
    /// `Error` so the next reconcile restarts the server. `None` means the
    /// caller should use its own fallback path.
    fn session_call<T>(
        &self,
        serial: Option<&str>,
        op: impl Fn(u16, &str) -> Result<T, SourceError>,
    ) -> Option<T> {
        if !self.is_enabled() {
            return None;
        }
        let (serial, port, session_id) = self.running_session(serial)?;
        match op(port, &session_id) {
            Ok(value) => return Some(value),
            Err(SourceError::InvalidSession) => {}
            Err(SourceError::Other(e)) => {
                self.mark_failed(&serial, e);
                return None;
            }
        }
        // Session expired (server restarted in place): open a new one once.
        let fresh = match create_session(port) {
            Ok(id) => id,
            Err(e) => {
                self.mark_failed(&serial, e);
                return None;
            }
        };
        if let Some(entry) = self.entries.lock().get_mut(&serial) {
            entry.session_id = Some(fresh.clone());
        }
        match op(port, &fresh) {
            Ok(value) => Some(value),
            Err(SourceError::InvalidSession) => {
                self.mark_failed(&serial, "session rejected by server".to_string());
                None
            }
            Err(SourceError::Other(e)) => {
                self.mark_failed(&serial, e);
                None
            }
        }
    }

    /// Record a runtime failure; the next reconcile restarts the server.
    fn mark_failed(&self, serial: &str, message: String) {
        log::warn!("[UIA2] {serial}: source request failed: {message}");
        let changed = self.entries.lock().get_mut(serial).is_some_and(|entry| {
            entry.session_id = None;
            entry.next_attempt = Instant::now();
            let next = UiAutomatorStatus {
                state: UiAutomatorState::Error,
                version: None,
                local_port: entry.port,
                message: Some(message),
            };
            let changed = entry.status != next;
            entry.status = next;
            changed
        });
        if changed {
            self.changed.notify_one();
        }
    }
}

/// Block until the device reports `sys.boot_completed=1` or
/// [`BOOT_READY_TIMEOUT`] elapses. Runs on the worker's blocking thread —
/// `adb_client` is synchronous I/O. `still_present` is re-checked every
/// poll so a device that disconnects mid-wait aborts immediately instead
/// of burning the whole timeout on shell calls that can only fail.
fn wait_for_boot(
    adb: &AdbManager,
    serial: &str,
    still_present: &dyn Fn() -> bool,
) -> Result<(), String> {
    let deadline = Instant::now() + BOOT_READY_TIMEOUT;
    loop {
        if !still_present() {
            return Err(format!("device {serial} is no longer connected"));
        }
        let r = adb.shell(Some(serial), "getprop sys.boot_completed");
        if r.success && r.output.as_deref().map(str::trim) == Some("1") {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "device did not finish booting within {}s",
                BOOT_READY_TIMEOUT.as_secs()
            ));
        }
        std::thread::sleep(BOOT_READY_POLL);
    }
}

/// Extract an [`AdbResult`]'s error message, falling back to `fallback` when
/// the result carries none (defensive — `AdbResult::err` always sets one, so
/// the `None` arm is unreachable through the real ADB path). Centralized so
/// the fallback arm is unit-testable instead of an inline `unwrap_or_else`
/// closure coverage can never execute.
fn adb_error_or(error: Option<String>, fallback: &str) -> String {
    error.unwrap_or_else(|| fallback.to_string())
}

/// Error mapper for [`free_local_port`] — binding an ephemeral loopback port
/// essentially never fails, so the mapping is a named fn (directly
/// unit-tested) rather than an inline `map_err` closure.
fn free_local_port_err(e: impl std::fmt::Display) -> String {
    format!("no free local port: {e}")
}

fn free_local_port() -> Result<u16, String> {
    std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .map_err(free_local_port_err)
}

fn forward(adb: &AdbManager, serial: &str, port: u16) -> Result<(), String> {
    let r = adb.forward_port(
        Some(serial),
        &format!("tcp:{port}"),
        &format!("tcp:{DEVICE_PORT}"),
    );
    if r.success {
        Ok(())
    } else {
        Err(adb_error_or(r.error, "adb forward failed"))
    }
}

fn json_body(response: &uia2_http::HttpResponse) -> Result<Value, String> {
    serde_json::from_slice(&response.body)
        .map_err(|e| format!("invalid JSON from server (HTTP {}): {e}", response.status))
}

/// `GET /status` — returns the server build version when ready.
fn server_status(port: u16) -> Result<String, String> {
    let response = uia2_http::request(port, "GET", "/status", None, STATUS_TIMEOUT)?;
    if response.status != 200 {
        return Err(format!("/status returned HTTP {}", response.status));
    }
    parse_status_version(&json_body(&response)?)
}

/// `server_status` with the outcome logged — the probe decides between
/// reuse, re-forward, and a full restart, so its result must stay
/// diagnosable in the log.
fn probe_status(serial: &str, port: u16) -> Option<String> {
    match server_status(port) {
        Ok(version) => {
            log::debug!("[UIA2] {serial}: /status OK (v{version})");
            Some(version)
        }
        Err(e) => {
            log::debug!("[UIA2] {serial}: /status failed: {e}");
            None
        }
    }
}

fn parse_status_version(body: &Value) -> Result<String, String> {
    let value = body.get("value").unwrap_or(body);
    if value.get("ready").and_then(Value::as_bool) == Some(false) {
        return Err("server not ready".to_string());
    }
    Ok(value
        .pointer("/build/version")
        .and_then(Value::as_str)
        .unwrap_or(UIA2_SERVER_VERSION)
        .to_string())
}

fn create_session(port: u16) -> Result<String, String> {
    let caps = r#"{"capabilities":{"firstMatch":[{}],"alwaysMatch":{"platformName":"Android"}}}"#;
    let response = uia2_http::request(port, "POST", "/session", Some(caps), STATUS_TIMEOUT * 5)?;
    let body = json_body(&response)?;
    if response.status != 200 {
        return Err(format!(
            "create session failed (HTTP {}): {}",
            response.status,
            error_message(&body)
        ));
    }
    parse_session_id(&body).ok_or_else(|| "create session: missing sessionId".to_string())
}

/// `POST /session` can 500 with "Got null UiAutomation from instrumentation"
/// while the server is still attaching after `am instrument` — retry briefly
/// before surfacing the error.
fn create_session_retry(port: u16) -> Result<String, String> {
    const ATTEMPTS: u32 = 5;
    #[cfg(not(test))]
    const RETRY_DELAY: Duration = Duration::from_secs(1);
    #[cfg(test)]
    const RETRY_DELAY: Duration = Duration::from_millis(20);
    let mut last = String::new();
    for attempt in 0..ATTEMPTS {
        match create_session(port) {
            Ok(id) => return Ok(id),
            Err(e) => {
                last = e;
                if attempt + 1 < ATTEMPTS {
                    std::thread::sleep(RETRY_DELAY);
                }
            }
        }
    }
    Err(last)
}

/// Quick `/source` sanity check used to verify a *reused* server still has a
/// working `UiAutomation`. A transient "window busy" error is retried twice.
fn source_works(port: u16, session_id: &str) -> bool {
    #[cfg(not(test))]
    const RETRY_DELAY: Duration = Duration::from_secs(1);
    #[cfg(test)]
    const RETRY_DELAY: Duration = Duration::from_millis(20);
    // `loop` instead of `for` so the tail expression stays `!` — every match
    // arm returns or continues, so the function needs no unreachable tail.
    let mut attempt = 0u32;
    loop {
        match fetch_source(port, session_id) {
            Ok(_) => return true,
            Err(SourceError::Other(_)) if attempt < 2 => {
                attempt += 1;
                std::thread::sleep(RETRY_DELAY);
            }
            Err(SourceError::InvalidSession | SourceError::Other(_)) => return false,
        }
    }
}

fn parse_session_id(body: &Value) -> Option<String> {
    body.get("sessionId")
        .and_then(Value::as_str)
        .or_else(|| body.pointer("/value/sessionId").and_then(Value::as_str))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn error_message(body: &Value) -> String {
    let value = body.get("value").unwrap_or(body);
    value
        .get("message")
        .or_else(|| value.get("error"))
        .and_then(Value::as_str)
        .unwrap_or("unknown error")
        .to_string()
}

#[derive(Debug)]
enum SourceError {
    InvalidSession,
    Other(String),
}

fn fetch_source(port: u16, session_id: &str) -> Result<String, SourceError> {
    let path = format!("/session/{session_id}/source");
    let response =
        uia2_http::request(port, "GET", &path, None, SOURCE_TIMEOUT).map_err(SourceError::Other)?;
    let body = json_body(&response).map_err(SourceError::Other)?;
    parse_source_response(response.status, body)
}

/// Whether an error response means the session id is stale (server
/// restarted in place) rather than a real failure.
fn is_invalid_session(status: u16, body: &Value) -> bool {
    if status != 404 {
        return false;
    }
    let error = body
        .pointer("/value/error")
        .and_then(Value::as_str)
        .unwrap_or_default();
    error == "invalid session id" || error.is_empty()
}

fn parse_source_response(status: u16, mut body: Value) -> Result<String, SourceError> {
    if status == 200 {
        return match body.get_mut("value").map(Value::take) {
            Some(Value::String(xml)) => Ok(xml),
            _ => Err(SourceError::Other("source: missing XML value".to_string())),
        };
    }
    if is_invalid_session(status, &body) {
        return Err(SourceError::InvalidSession);
    }
    Err(SourceError::Other(format!(
        "source failed (HTTP {status}): {}",
        error_message(&body)
    )))
}

/// W3C Actions payload for a single-finger gesture: move to `(x1, y1)`,
/// pointer down, move to `(x2, y2)` over `duration_ms`, pointer up.
/// A tap is `x1 == x2, y1 == y2, duration_ms == 0`.
fn touch_actions(x1: i32, y1: i32, x2: i32, y2: i32, duration_ms: u64) -> String {
    format!(
        r#"{{"actions":[{{"type":"pointer","id":"mcp-finger","parameters":{{"pointerType":"touch"}},"actions":[{{"type":"pointerMove","duration":0,"x":{x1},"y":{y1},"origin":"viewport"}},{{"type":"pointerDown","button":0}},{{"type":"pointerMove","duration":{duration_ms},"x":{x2},"y":{y2},"origin":"viewport"}},{{"type":"pointerUp","button":0}}]}}]}}"#
    )
}

/// `POST /session/:id/actions` — perform a W3C touch gesture.
fn post_actions(port: u16, session_id: &str, actions: &str) -> Result<(), SourceError> {
    let path = format!("/session/{session_id}/actions");
    let response = uia2_http::request(port, "POST", &path, Some(actions), SOURCE_TIMEOUT)
        .map_err(SourceError::Other)?;
    if response.status == 200 {
        return Ok(());
    }
    let body = json_body(&response).map_err(SourceError::Other)?;
    if is_invalid_session(response.status, &body) {
        return Err(SourceError::InvalidSession);
    }
    Err(SourceError::Other(format!(
        "actions failed (HTTP {}): {}",
        response.status,
        error_message(&body)
    )))
}

/// `POST /session/:id/appium/device/set_clipboard` — writes `text` to the
/// device clipboard as base64-encoded plaintext (the wire format Appium
/// drivers use).
fn post_set_clipboard(port: u16, session_id: &str, text: &str) -> Result<(), SourceError> {
    use base64::Engine;
    let content = base64::engine::general_purpose::STANDARD.encode(text.as_bytes());
    let path = format!("/session/{session_id}/appium/device/set_clipboard");
    let body = serde_json::json!({"content": content, "contentType": "plaintext"}).to_string();
    let response = uia2_http::request(port, "POST", &path, Some(&body), SOURCE_TIMEOUT)
        .map_err(SourceError::Other)?;
    if response.status == 200 {
        return Ok(());
    }
    let body = json_body(&response).map_err(SourceError::Other)?;
    if is_invalid_session(response.status, &body) {
        return Err(SourceError::InvalidSession);
    }
    Err(SourceError::Other(format!(
        "set_clipboard failed (HTTP {}): {}",
        response.status,
        error_message(&body)
    )))
}

/// `GET /session/:id/screenshot` — returns the PNG screenshot bytes
/// (the endpoint responds with base64-encoded image data).
fn fetch_screenshot(port: u16, session_id: &str) -> Result<Vec<u8>, SourceError> {
    use base64::Engine;
    let path = format!("/session/{session_id}/screenshot");
    let response =
        uia2_http::request(port, "GET", &path, None, SOURCE_TIMEOUT).map_err(SourceError::Other)?;
    let body = json_body(&response).map_err(SourceError::Other)?;
    if response.status == 200 {
        return body.get("value").and_then(Value::as_str).map_or_else(
            || {
                Err(SourceError::Other(
                    "screenshot: missing base64 value".to_string(),
                ))
            },
            |b64| {
                base64::engine::general_purpose::STANDARD
                    .decode(b64)
                    .map_err(|e| SourceError::Other(format!("screenshot base64 decode: {e}")))
            },
        );
    }
    if is_invalid_session(response.status, &body) {
        return Err(SourceError::InvalidSession);
    }
    Err(SourceError::Other(format!(
        "screenshot failed (HTTP {}): {}",
        response.status,
        error_message(&body)
    )))
}

/// Stop the on-device instrumentation and release the `adb forward` rule
/// for `serial`. Best-effort cleanup for device removal, feature disable
/// and app shutdown — failures are only logged (the device may be gone).
fn stop_device_server(adb: &AdbManager, serial: &str, port: Option<u16>) {
    let r = adb.shell(
        Some(serial),
        &format!("am force-stop {TEST_PACKAGE}; am force-stop {SERVER_PACKAGE}"),
    );
    if !r.success {
        // Hoisted out of `log::debug!` so the error mapping runs regardless of
        // the log level — arguments inside the macro are only evaluated when
        // debug logging is enabled.
        let err = adb_error_or(r.error, "unknown");
        log::debug!("[UIA2] {serial}: force-stop failed ({err})");
    }
    if let Some(port) = port {
        let r = adb.forward_remove(Some(serial), &format!("tcp:{port}"));
        if !r.success {
            let err = adb_error_or(r.error, "unknown");
            log::debug!("[UIA2] {serial}: forward_remove tcp:{port} failed ({err})");
        }
    }
}

/// Test seam: when set, overrides the base directory [`apk_cache_path`]
/// uses. Written once per test process by [`prepare_test_apk_cache`];
/// never set in production builds, so the override costs one atomic load.
static APK_CACHE_DIR_OVERRIDE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Base directory for cached UiAutomator2 APKs.
fn apk_cache_path(asset: &str) -> PathBuf {
    let dir = APK_CACHE_DIR_OVERRIDE
        .get()
        .cloned()
        .unwrap_or_else(crate::runtime_assets::data_dir);
    dir.join(format!(
        "uiautomator2-server-v{UIA2_SERVER_VERSION}-{asset}"
    ))
}

/// Release download URL for a UiAutomator2 APK asset.
fn apk_url(asset: &str) -> String {
    format!(
        "https://github.com/appium/appium-uiautomator2-server/releases/download/v{UIA2_SERVER_VERSION}/{asset}"
    )
}

const SERVER_ASSET: &str = "appium-uiautomator2-server-v10.6.6.apk";
const TEST_ASSET: &str = "appium-uiautomator2-server-debug-androidTest.apk";
/// SHA-256 digests of the release assets, as published on
/// `github.com/appium/appium-uiautomator2-server/releases/tag/v10.6.6`.
const SERVER_APK_SHA256: &str = "8ff760a2a86b487f53090fbdcd5b0360e67d02bb811887d527a9557b0d59c80d";
const TEST_APK_SHA256: &str = "e6f729287d72351388fd66597c35b69988b9091a7011954bf92a55d416cb1e1c";

/// Fixed body written by [`seed_fake_apk`] for every asset in test builds.
#[cfg(test)]
const FAKE_APK_BODY: &[u8] = b"android-mcp fake uiautomator2 apk";

/// Point [`APK_CACHE_DIR_OVERRIDE`] at a per-process temp dir so APK
/// caching stays hermetic — test builds only.
#[cfg(test)]
fn prepare_test_apk_cache() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let dir = std::env::temp_dir().join(format!("android-mcp-uia2-apk-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let _ = APK_CACHE_DIR_OVERRIDE.set(dir);
    });
}

/// Test builds: write the fixed fake APK to `path` so `download_cached`'s
/// validated-cache early return accepts it — no network, deterministic
/// bytes for `adb push` assertions.
#[cfg(test)]
fn seed_fake_apk(path: &std::path::Path) -> Result<(), String> {
    // `apk_cache_path` always joins a file name onto a base dir, so the
    // parent is never missing.
    let dir = path.parent().expect("apk path always has a parent dir");
    std::fs::create_dir_all(dir).map_err(|e| format!("test apk dir: {e}"))?;
    std::fs::write(path, FAKE_APK_BODY).map_err(|e| format!("test apk write: {e}"))
}

// `#[cfg(test)]` thread-local: when set to an asset name, [`ensure_apk`]
// reports an error for that asset so the `?` arms in [`install_if_needed`]
// are reachable — `download_cached` is always satisfied by the seeded fake
// APK in tests, so the real error path cannot be exercised without injection.
// Thread-local (not a process-global atomic) because the suite runs tests in
// parallel and a global flag could be consumed by an unrelated concurrent
// install.
#[cfg(test)]
thread_local! {
    static FAIL_ENSURE_APK_ASSET: std::cell::Cell<Option<&'static str>> =
        const { std::cell::Cell::new(None) };
}

/// Materialize the APK for `asset`: reuse the cache when a validated copy
/// exists, otherwise download the pinned GitHub release asset. Test builds
/// pre-seed a fake APK so the download path is never exercised.
fn ensure_apk(asset: &str, sha256: &str) -> Result<PathBuf, String> {
    #[cfg(test)]
    if FAIL_ENSURE_APK_ASSET.with(|c| c.get().is_some_and(|a| a == asset)) {
        return Err(format!("injected ensure_apk failure for {asset}"));
    }
    #[cfg(test)]
    prepare_test_apk_cache();
    let path = apk_cache_path(asset);
    #[cfg(test)]
    seed_fake_apk(&path)?;
    // In test builds the seeded fake APK is accepted unconditionally — the
    // release digests only exist to verify real downloads.
    let expected = (!cfg!(test)).then_some(sha256);
    crate::runtime_assets::download_cached(&path, &apk_url(asset), expected)?;
    Ok(path)
}

/// `versionName=` of the installed server package, from `dumpsys package`.
fn parse_version_name(dumpsys: &str) -> Option<&str> {
    dumpsys
        .lines()
        .find_map(|l| l.trim().strip_prefix("versionName="))
        .map(str::trim)
        .filter(|v| !v.is_empty())
}

/// `on_install` is `&mut dyn FnMut` (not `impl FnOnce`) so every call site —
/// production `ensure_running` and all tests — shares ONE monomorphization.
/// Per-instantiation line coverage then aggregates across calls, letting the
/// early-return, wrong-version-uninstall and partial-install paths combine.
fn install_if_needed(
    adb: &AdbManager,
    serial: &str,
    on_install: &mut dyn FnMut(),
) -> Result<(), String> {
    let probe = adb.shell(
        Some(serial),
        &format!("dumpsys package {SERVER_PACKAGE} | grep versionName; pm path {TEST_PACKAGE}"),
    );
    let text = probe.output.unwrap_or_default();
    let installed = parse_version_name(&text);
    let server_ok = installed == Some(UIA2_SERVER_VERSION);
    let test_ok = text.lines().any(|l| l.trim_start().starts_with("package:"));
    if server_ok && test_ok {
        return Ok(());
    }
    on_install();
    let server_apk = ensure_apk(SERVER_ASSET, SERVER_APK_SHA256)?;
    let test_apk = ensure_apk(TEST_ASSET, TEST_APK_SHA256)?;
    if installed.is_some() && !server_ok {
        // Different release: both APKs must match (shared signature).
        let _ = adb.uninstall(Some(serial), TEST_PACKAGE);
        let _ = adb.uninstall(Some(serial), SERVER_PACKAGE);
    }
    if !server_ok {
        install_apk(adb, serial, &server_apk, "uia2-server.apk")?;
    }
    // Reaching this point means `!(server_ok && test_ok)` (early return
    // above), so at least one APK is missing or mismatched. The test APK
    // shares the server APK's signature — whenever the server had to be
    // (re)installed the test APK must match it, and a lone missing test
    // APK needs installing too. The install is therefore unconditional;
    // an `if` here would be dead conditional code.
    install_apk(adb, serial, &test_apk, "uia2-server-test.apk")?;
    Ok(())
}

fn install_apk(
    adb: &AdbManager,
    serial: &str,
    local: &std::path::Path,
    name: &str,
) -> Result<(), String> {
    let remote = format!("{REMOTE_APK_DIR}/{name}");
    let push = adb.push(Some(serial), &local.to_string_lossy(), &remote);
    if !push.success {
        return Err(adb_error_or(push.error, "push failed"));
    }
    // `-g` (grant runtime permissions) is unsupported before Android 6.
    let mut result = String::new();
    for flags in ["-r -t -g", "-r -t"] {
        result = adb
            .shell(Some(serial), &format!("pm install {flags} {remote} 2>&1"))
            .output
            .unwrap_or_default();
        if result.contains("Success") {
            break;
        }
    }
    let _ = adb.shell(Some(serial), &format!("rm -f {remote}"));
    if result.contains("Success") {
        log::info!("[UIA2] {serial}: installed {name}");
        Ok(())
    } else {
        Err(format!("install {name} failed: {}", result.trim()))
    }
}

fn start_instrumentation(adb: &AdbManager, serial: &str) -> Result<(), String> {
    let _ = adb.shell(
        Some(serial),
        &format!("am force-stop {TEST_PACKAGE}; am force-stop {SERVER_PACKAGE}"),
    );
    // `am instrument -w` blocks until the instrumentation finishes. The
    // blocking matters: `UiAutomation` is a Binder connection owned by the
    // `am` process, so as soon as `am` exits the framework disconnects it and
    // every `POST /session` fails with "Got null UiAutomation". The command
    // therefore runs on a dedicated thread whose adb shell stream stays open
    // for the server's lifetime; `stop_device_server` force-stops the
    // packages, `am` observes the finish and this thread exits.
    let serial_owned = serial.to_string();
    let spawned = spawn_worker_thread(format!("uia2-am-{serial}"), move || {
        let adb = match AdbManager::new() {
            Ok(adb) => adb,
            Err(e) => {
                log::warn!("[UIA2] {serial_owned}: cannot open instrumentation shell: {e}");
                return;
            }
        };
        let r = adb.shell(
            Some(&serial_owned),
            &format!("am instrument -w -e disableAnalytics true {INSTRUMENTATION} 2>&1"),
        );
        let out = r.output.unwrap_or_default();
        let failed = !r.success || out.contains("INSTRUMENTATION_FAILED") || out.contains("Error:");
        log::info!(
            "[UIA2] {serial_owned}: instrumentation shell exited{}{}",
            if failed { " (failed)" } else { "" },
            if failed {
                format!(": {}", r.error.unwrap_or(out).trim())
            } else {
                String::new()
            }
        );
    });
    spawned.map_err(|e| format!("failed to spawn instrumentation thread: {e}"))?;
    Ok(())
}

fn wait_ready(port: u16, still_present: &dyn Fn() -> bool) -> Result<String, String> {
    let deadline = Instant::now() + STARTUP_TIMEOUT;
    loop {
        if !still_present() {
            return Err("device is no longer connected".to_string());
        }
        match server_status(port) {
            Ok(version) => return Ok(version),
            Err(e) if Instant::now() >= deadline => {
                return Err(format!(
                    "server not ready after {}s: {e}",
                    STARTUP_TIMEOUT.as_secs()
                ));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(500)),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::significant_drop_tightening,
        reason = "FakeAdb/MockUia2 are RAII guards that must stay alive for the whole test"
    )]
    use super::*;
    use serde_json::json;
    use std::io::{Read, Write};

    #[test]
    fn backoff_grows_and_caps() {
        assert_eq!(backoff(1), Duration::from_secs(5));
        assert_eq!(backoff(2), Duration::from_secs(10));
        assert_eq!(backoff(4), Duration::from_secs(40));
        assert_eq!(backoff(50), MAX_BACKOFF);
    }

    #[test]
    fn server_asset_matches_version() {
        assert!(SERVER_ASSET.contains(UIA2_SERVER_VERSION));
    }

    #[test]
    fn parses_installed_version() {
        let out = "    versionCode=1 minSdk=21\n    versionName=10.6.6\npackage:/data/app/x.apk\n";
        assert_eq!(parse_version_name(out), Some("10.6.6"));
        assert_eq!(parse_version_name("package:/x.apk"), None);
    }

    #[test]
    fn parses_status_and_session() {
        let status = json!({"value": {"ready": true, "build": {"version": "10.6.6"}}});
        assert_eq!(parse_status_version(&status).unwrap(), "10.6.6");
        assert!(parse_status_version(&json!({"value": {"ready": false}})).is_err());
        assert_eq!(
            parse_session_id(&json!({"sessionId": "abc", "value": {}})).as_deref(),
            Some("abc")
        );
        assert_eq!(
            parse_session_id(&json!({"value": {"sessionId": "def"}})).as_deref(),
            Some("def")
        );
        assert_eq!(parse_session_id(&json!({"value": {}})), None);
    }

    #[test]
    fn source_response_classification() {
        let ok = parse_source_response(200, json!({"value": "<hierarchy/>"}));
        assert_eq!(ok.ok().as_deref(), Some("<hierarchy/>"));
        let invalid = parse_source_response(
            404,
            json!({"value": {"error": "invalid session id", "message": "gone"}}),
        );
        assert!(matches!(invalid, Err(SourceError::InvalidSession)));
        let other = parse_source_response(500, json!({"value": {"error": "unknown error"}}));
        assert!(matches!(other, Err(SourceError::Other(_))));
    }

    /// Total request size in bytes once the head has arrived: position of
    /// the `\r\n\r\n` terminator + 4 + the declared `Content-Length` body.
    /// `None` while the head terminator is still missing.
    fn request_len(buf: &[u8]) -> Option<usize> {
        let p = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
        let head = String::from_utf8_lossy(&buf[..p]);
        let len = head
            .lines()
            .find_map(|l| {
                let (k, v) = l.split_once(':')?;
                k.trim()
                    .eq_ignore_ascii_case("content-length")
                    .then(|| v.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        Some(p + 4 + len)
    }

    /// True once `buf` holds the complete request (head + declared body).
    fn request_complete(buf: &[u8]) -> bool {
        request_len(buf).is_some_and(|want| buf.len() >= want)
    }

    /// Drain the request head + `Content-Length` body from `stream`.
    /// Closing the socket with unread body bytes makes Windows send RST,
    /// which can discard the reply before the client reads it (flaky os
    /// error 10053) — so mocks must consume the whole request first.
    fn drain_request(stream: &mut std::net::TcpStream) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        while buf.len() < (1 << 22) && !request_complete(&buf) {
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
            }
        }
        buf
    }

    /// One-shot mock HTTP server returning `body` with HTTP `status`.
    fn mock_server(status: u16, body: &'static str) -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            drop(listener.accept().map(|(mut stream, _)| {
                let _buf = drain_request(&mut stream);
                let reply = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(reply.as_bytes());
            }));
        });
        port
    }

    #[test]
    fn mock_servers_tolerate_truncated_requests() {
        // Complete head + declared Content-Length body that never arrives,
        // then EOF: `drain_request` must give up on `Ok(0)` and the mock
        // still writes its canned reply before closing.
        for port in [mock_server(200, "{}"), MockUia2::bare().port] {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.write_all(
                b"POST /session/s/actions HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\n",
            )
            .unwrap();
            s.shutdown(std::net::Shutdown::Write).unwrap();
            let mut resp = Vec::new();
            let mut b = [0u8; 512];
            while let Ok(n) = s.read(&mut b) {
                if n == 0 {
                    break;
                }
                resp.extend_from_slice(&b[..n]);
            }
            let text = String::from_utf8_lossy(&resp);
            assert!(text.starts_with("HTTP/1.1"), "port {port}: {text:?}");
        }
    }

    #[test]
    fn fetches_source_and_status_over_http() {
        let port = mock_server(200, r#"{"value":"<hierarchy rotation=\"0\"/>"}"#);
        assert_eq!(
            fetch_source(port, "s1").ok().as_deref(),
            Some(r#"<hierarchy rotation="0"/>"#)
        );
        let port = mock_server(
            200,
            r#"{"value":{"ready":true,"build":{"version":"10.6.6"}}}"#,
        );
        assert_eq!(server_status(port).unwrap(), "10.6.6");
        let port = mock_server(200, r#"{"sessionId":"s2","value":{"capabilities":{}}}"#);
        assert_eq!(create_session(port).unwrap(), "s2");
    }

    #[test]
    fn page_source_uses_running_session_and_marks_failures() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        assert_eq!(servers.page_source(Some("dev")), None);

        let port = mock_server(200, r#"{"value":"<hierarchy/>"}"#);
        {
            let mut entries = servers.entries.lock();
            let mut entry = Entry::new(true);
            entry.status.state = UiAutomatorState::Running;
            entry.port = Some(port);
            entry.session_id = Some("s".to_string());
            entries.insert("dev".to_string(), entry);
        }
        assert_eq!(servers.page_source(None).as_deref(), Some("<hierarchy/>"));

        // Nothing listens on the old port any more → marked as error.
        assert_eq!(servers.page_source(Some("dev")), None);
        let status = servers.status("dev").unwrap();
        assert_eq!(status.state, UiAutomatorState::Error);
        assert!(status.message.is_some());
    }

    #[test]
    fn reconcile_tracks_devices_when_disabled() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(false)));
        servers.reconcile(&["a".to_string(), "b".to_string()]);
        assert_eq!(
            servers.status("a").unwrap().state,
            UiAutomatorState::Disabled
        );
        assert_eq!(servers.page_source(Some("a")), None);
        servers.reconcile(&["b".to_string()]);
        assert!(servers.status("a").is_none());
        assert!(servers.status("b").is_some());
    }

    // ---------- test infrastructure ----------

    use crate::testutil::ShellReply;

    /// Scriptable UiAutomator2 HTTP endpoint. Each accepted connection is
    /// answered from the FIFO `script` first, then the first matching static
    /// `route` (path substring → status, body). Every request line is
    /// recorded as `"METHOD path"`.
    struct MockUia2 {
        port: u16,
        inner: std::sync::Arc<std::sync::Mutex<MockInner>>,
    }

    #[derive(Default)]
    struct MockInner {
        script: std::collections::VecDeque<(u16, String)>,
        /// Per-path FIFO scripts: `(path_substring, replies)` — consumed
        /// before the global script and static routes, in request order.
        path_scripts: Vec<(String, std::collections::VecDeque<(u16, String)>)>,
        routes: Vec<(String, u16, String)>,
        requests: Vec<String>,
    }

    impl MockUia2 {
        /// Endpoint with the standard happy-path routes:
        /// `/status` ready, `POST /session` → `sess-1`, `/source` → hierarchy
        /// XML, `/screenshot` → base64 "hello", `/actions` → `{}`.
        fn start() -> Self {
            let this = Self::bare();
            this.route("/source", 200, r#"{"value":"<hierarchy/>"}"#);
            this.route("/screenshot", 200, r#"{"value":"aGVsbG8="}"#);
            this.route("/actions", 200, "{}");
            this.route(
                "/status",
                200,
                r#"{"value":{"ready":true,"build":{"version":"10.6.6"}}}"#,
            );
            this.route(
                "/session",
                200,
                r#"{"sessionId":"sess-1","value":{"capabilities":{}}}"#,
            );
            this
        }

        /// Endpoint with no routes — every request gets 404 unless scripted.
        fn bare() -> Self {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let inner = std::sync::Arc::new(std::sync::Mutex::new(MockInner::default()));
            let shared = std::sync::Arc::clone(&inner);
            std::thread::spawn(move || {
                // `map_while` stops at the first accept error — no `let-else`
                // arm that tests could never reach.
                for mut stream in listener.incoming().map_while(std::result::Result::ok) {
                    let shared = std::sync::Arc::clone(&shared);
                    std::thread::spawn(move || {
                        // Drain head + body before replying — closing with
                        // unread request bytes makes Windows send RST, which
                        // can discard the response (flaky os error 10053).
                        let buf = drain_request(&mut stream);
                        let head = String::from_utf8_lossy(&buf);
                        let request_line = head.lines().next().unwrap_or("").to_string();
                        let path = request_line
                            .split_whitespace()
                            .nth(1)
                            .unwrap_or("")
                            .to_string();
                        let (status, body) = {
                            let mut st = shared.lock().unwrap();
                            st.requests.push(request_line);
                            // Per-path script first (path substring match),
                            // then the global FIFO, then static routes.
                            let pathed = st.path_scripts.iter_mut().find_map(|(sub, q)| {
                                (path.contains(sub.as_str()) && !q.is_empty())
                                    .then(|| q.pop_front())
                                    .flatten()
                            });
                            if let Some((s, b)) = pathed {
                                (s, b)
                            } else if let Some((s, b)) = st.script.pop_front() {
                                (s, b)
                            } else {
                                st.routes
                                    .iter()
                                    .find(|(sub, _, _)| path.contains(sub.as_str()))
                                    .map_or_else(
                                        || (404u16, "{}".to_string()),
                                        |(_, s, b)| (*s, b.clone()),
                                    )
                            }
                        };
                        let reply = format!(
                            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(reply.as_bytes());
                    });
                }
            });
            Self { port, inner }
        }

        fn route(&self, path_sub: &str, status: u16, body: &str) {
            self.inner.lock().unwrap().routes.push((
                path_sub.to_string(),
                status,
                body.to_string(),
            ));
        }

        /// Queue FIFO replies consumed before routes, in request order.
        fn script(&self, replies: &[(u16, &str)]) {
            let mut st = self.inner.lock().unwrap();
            for (s, b) in replies {
                st.script.push_back((*s, (*b).to_string()));
            }
        }

        /// Queue FIFO replies for requests whose path contains `path_sub`,
        /// consumed before the global script and static routes.
        fn script_for(&self, path_sub: &str, replies: &[(u16, &str)]) {
            let mut st = self.inner.lock().unwrap();
            let idx = st
                .path_scripts
                .iter()
                .position(|(sub, _)| sub == path_sub)
                .unwrap_or_else(|| {
                    st.path_scripts
                        .push((path_sub.to_string(), std::collections::VecDeque::new()));
                    st.path_scripts.len() - 1
                });
            let q = &mut st.path_scripts[idx].1;
            for (s, b) in replies {
                q.push_back((*s, (*b).to_string()));
            }
        }

        /// `SocketAddr` the mock listens on — for `map_device_endpoint`.
        fn addr(&self) -> std::net::SocketAddr {
            std::net::SocketAddr::from(([127, 0, 0, 1], self.port))
        }

        fn requests(&self) -> Vec<String> {
            self.inner.lock().unwrap().requests.clone()
        }

        fn hits(&self, needle: &str) -> usize {
            self.requests()
                .iter()
                .filter(|r| r.contains(needle))
                .count()
        }
    }

    /// Poll `cond` until it returns true or ~`timeout` elapses.
    ///
    /// Written as a single `satisfied` accumulator so every line runs on the
    /// normal poll path — a trailing `cond()` after the loop would only run
    /// on the timeout path and leave an uncoverable cold region.
    fn wait_until(timeout: Duration, mut cond: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        let mut satisfied = cond();
        while !satisfied && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
            satisfied = cond();
        }
        satisfied
    }

    #[test]
    fn mock_uia2_drains_bodies_and_tolerates_truncated_peers() {
        let mock = MockUia2::bare();

        // (a) Head first, body trickling in afterwards → the drain loop's
        // `Ok(n)` arm runs until Content-Length is satisfied; unrouted path
        // → the 404 default arm.
        {
            let mut s = std::net::TcpStream::connect(mock.addr()).unwrap();
            s.write_all(b"POST /drain-me HTTP/1.1\r\nHost: x\r\nContent-Length: 100\r\n\r\n")
                .unwrap();
            s.write_all(&[b'a'; 40]).unwrap();
            std::thread::sleep(Duration::from_millis(50));
            s.write_all(&[b'b'; 60]).unwrap();
            let mut buf = [0u8; 256];
            let _ = s.read(&mut buf); // 404 reply
        }

        // (b) Truncated body + close → drain loop hits `Ok(0) | Err(_) => break`.
        {
            let mut s = std::net::TcpStream::connect(mock.addr()).unwrap();
            s.write_all(b"POST /cut-me HTTP/1.1\r\nHost: x\r\nContent-Length: 500\r\n\r\nshort")
                .unwrap();
            drop(s); // FIN → server read returns Ok(0) mid-drain
        }

        // (c) Connect + close with no bytes at all → header loop's
        // `Ok(0) | Err(_) => break` arm.
        {
            let s = std::net::TcpStream::connect(mock.addr()).unwrap();
            drop(s);
        }

        assert!(wait_until(Duration::from_secs(5), || {
            mock.hits("POST /drain-me") >= 1 && mock.hits("POST /cut-me") >= 1
        }));

        // wait_until's post-loop `cond()` runs when the deadline expires false.
        assert!(!wait_until(Duration::from_millis(60), || false));
    }

    #[test]
    fn mock_script_for_reuses_and_adds_path_entries() {
        let mock = MockUia2::bare();
        // First call for a path → `position` misses on the empty list and
        // `unwrap_or_else` pushes the entry; second call for the same path →
        // `position` finds it (covers the lookup closure); a different path →
        // `position` scans the existing entry and misses again.
        mock.script_for("/alpha", &[(200, "{}")]);
        mock.script_for("/alpha", &[(200, "{}")]);
        mock.script_for("/beta", &[(200, "{}")]);
        // Sanity: both scripted paths resolve through the per-path FIFO.
        for path in ["/alpha", "/beta"] {
            let resp =
                uia2_http::request(mock.port, "GET", path, None, Duration::from_secs(2)).unwrap();
            assert_eq!(resp.status, 200, "path {path}");
        }
    }

    /// FakeAdb with one ready device whose `sys.boot_completed` reports 1.
    fn adb_booted(serial: &str) -> crate::testutil::FakeAdb {
        let adb =
            crate::testutil::FakeAdb::start_with(vec![crate::testutil::FakeDevice::ready(serial)]);
        adb.on_shell(
            Some(serial),
            "getprop sys.boot_completed",
            ShellReply::text("1\n"),
        );
        adb
    }

    /// Insert a crafted Running entry pointing at `port`/`session`.
    fn insert_running(servers: &UiAutomatorServers, serial: &str, port: u16, session: &str) {
        let mut entries = servers.entries.lock();
        let mut entry = Entry::new(true);
        entry.status.state = UiAutomatorState::Running;
        entry.port = Some(port);
        entry.session_id = Some(session.to_string());
        entries.insert(serial.to_string(), entry);
    }

    // ---------- registry basics ----------

    #[test]
    fn registry_new_exposes_enabled_flag_and_notify() {
        let on = UiAutomatorServers::new(true);
        assert!(on.is_enabled());
        assert!(on.status("nope").is_none());
        let _ = on.changed();
        let off = UiAutomatorServers::new(false);
        assert!(!off.is_enabled());
    }

    #[test]
    fn set_enabled_flips_state_and_resets_disabled_entries() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        // Same-value flip is a no-op.
        servers.set_enabled(true);
        assert!(servers.is_enabled());

        insert_running(servers, "dev", 40000, "s");
        servers.set_enabled(false);
        assert!(!servers.is_enabled());
        let status = servers.status("dev").unwrap();
        assert_eq!(status.state, UiAutomatorState::Disabled);
        assert!(servers.entries.lock()["dev"].session_id.is_none());

        servers.entries.lock().get_mut("dev").unwrap().status =
            UiAutomatorStatus::new(UiAutomatorState::Running);
        servers.set_enabled(true);
        assert!(servers.is_enabled());
        assert_eq!(
            servers.status("dev").unwrap().state,
            UiAutomatorState::Running,
            "an entry that is no longer Disabled must not be reset while enabling"
        );
        servers.entries.lock().get_mut("dev").unwrap().status =
            UiAutomatorStatus::new(UiAutomatorState::Disabled);
        servers.set_enabled(false);
        servers.set_enabled(true);
        let status = servers.status("dev").unwrap();
        assert_eq!(status.state, UiAutomatorState::Stopped);
        assert_eq!(servers.entries.lock()["dev"].failures, 0);
    }

    #[test]
    fn set_enabled_disable_tears_down_devices_best_effort() {
        let _adb = adb_booted("dev");
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        insert_running(servers, "dev", 45678, "s");
        servers.set_enabled(false);
        // The detached teardown thread force-stops + removes the forward.
        assert!(wait_until(Duration::from_secs(5), || {
            _adb.saw_request("am force-stop") && _adb.saw_request("killforward")
        }));
    }

    // ---------- restart / stop_all / set_state / finish_worker ----------

    #[test]
    fn restart_rejects_disabled_untracked_and_busy() {
        let off: &'static UiAutomatorServers = Box::leak(Box::new(UiAutomatorServers::new(false)));
        assert!(off.restart("dev").unwrap_err().contains("disabled"));

        let on: &'static UiAutomatorServers = Box::leak(Box::new(UiAutomatorServers::new(true)));
        assert!(on.restart("ghost").unwrap_err().contains("not tracked"));

        {
            let mut entries = on.entries.lock();
            let mut entry = Entry::new(true);
            entry.busy = true;
            entries.insert("dev".to_string(), entry);
        }
        assert!(on.restart("dev").unwrap_err().contains("busy"));
    }

    #[test]
    fn worker_spawn_failures_reset_busy_and_surface_errors() {
        // No adb needed: the injected spawn failure fires before any worker
        // I/O, and `reconcile`/`restart` call `spawn_worker_thread` inline.
        // The failure hook is process-global, so serialize against the other
        // spawn-failure tests (most already hold this lock through FakeAdb).
        let _lock = crate::testutil::fake_adb_lock();
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));

        // reconcile creates the entry, marks it busy, then the armed
        // spawn_worker_thread fails → the Err arm clears busy again.
        fail_next_thread_spawn();
        servers.reconcile(&["dev-spawn".to_string()]);
        {
            let entries = servers.entries.lock();
            let entry = &entries["dev-spawn"];
            assert!(!entry.busy, "busy must be reset after spawn failure");
            assert_eq!(entry.status.state, UiAutomatorState::Stopped);
        }

        // restart hits the same seam → Err surfaces and busy is cleared.
        fail_next_thread_spawn();
        let err = servers.restart("dev-spawn").unwrap_err();
        assert!(
            err.contains("failed to spawn restart worker"),
            "unexpected: {err}"
        );
        assert!(!servers.entries.lock()["dev-spawn"].busy);
    }

    #[test]
    fn spawn_failure_tolerates_entry_removed_before_cleanup() {
        let _lock = crate::testutil::fake_adb_lock();
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        servers
            .entries
            .lock()
            .insert("dev-restart".to_string(), Entry::new(true));
        fail_next_thread_spawn_with(move || {
            servers.entries.lock().remove("dev-restart");
        });
        let err = servers.restart("dev-restart").unwrap_err();
        assert!(err.contains("failed to spawn restart worker"), "{err}");
        assert!(servers.status("dev-restart").is_none());

        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        fail_next_thread_spawn_with(move || {
            servers.entries.lock().remove("dev-reconcile");
        });
        servers.reconcile(&["dev-reconcile".to_string()]);
        assert!(servers.status("dev-reconcile").is_none());
    }

    #[tokio::test]
    async fn finish_worker_with_unchanged_status_does_not_notify() {
        let servers = UiAutomatorServers::new(true);
        let port = 46030;
        let mut entry = Entry::new(true);
        entry.port = Some(port);
        entry.session_id = Some("session".to_string());
        entry.status = UiAutomatorStatus {
            state: UiAutomatorState::Running,
            version: Some("v".to_string()),
            local_port: Some(port),
            message: None,
        };
        servers.entries.lock().insert("dev".to_string(), entry);
        let notified = servers.changed.notified();
        servers.finish_worker(
            "dev",
            Ok(Ready {
                port,
                session_id: "session".to_string(),
                version: "v".to_string(),
            }),
        );
        assert_eq!(
            servers.status("dev").unwrap().state,
            UiAutomatorState::Running
        );
        assert!(
            tokio::time::timeout(Duration::from_millis(20), notified)
                .await
                .is_err(),
            "an unchanged worker result must not publish a change notification"
        );
    }

    #[test]
    fn restart_spawns_worker_that_completes() {
        let adb = adb_booted("dev");
        let mock = MockUia2::start();
        adb.map_device_endpoint("tcp:6790", mock.addr());
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        servers
            .entries
            .lock()
            .insert("dev".to_string(), Entry::new(true));

        servers.restart("dev").unwrap();
        assert!(wait_until(Duration::from_secs(15), || {
            servers
                .status("dev")
                .is_some_and(|s| s.state == UiAutomatorState::Running)
        }));
        assert_eq!(
            servers.status("dev").unwrap().version.as_deref(),
            Some("10.6.6")
        );
    }

    #[test]
    fn stop_all_is_noop_when_empty_and_stops_tracked() {
        let empty: &'static UiAutomatorServers = Box::leak(Box::new(UiAutomatorServers::new(true)));
        empty.stop_all(); // returns before touching ADB

        let adb = adb_booted("dev");
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        insert_running(servers, "dev", 45679, "s");
        servers.stop_all();
        assert!(wait_until(Duration::from_secs(5), || {
            adb.saw_request("am force-stop") && adb.saw_request("killforward")
        }));
    }

    #[test]
    fn set_state_updates_status_and_notifies() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        servers
            .entries
            .lock()
            .insert("dev".to_string(), Entry::new(true));
        servers.set_state("dev", UiAutomatorState::Installing, Some(1234));
        let status = servers.status("dev").unwrap();
        assert_eq!(status.state, UiAutomatorState::Installing);
        assert_eq!(status.local_port, Some(1234));
        // Unknown serial → no entry → no change, no panic.
        servers.set_state("ghost", UiAutomatorState::Error, None);
        assert!(servers.status("ghost").is_none());
    }

    #[test]
    fn finish_worker_records_ready_and_error() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        // Missing entry → early return.
        servers.finish_worker("ghost", Err("boom".to_string()));

        servers
            .entries
            .lock()
            .insert("dev".to_string(), Entry::new(true));
        servers.finish_worker(
            "dev",
            Ok(Ready {
                port: 1111,
                session_id: "s1".to_string(),
                version: "10.6.6".to_string(),
            }),
        );
        let status = servers.status("dev").unwrap();
        assert_eq!(status.state, UiAutomatorState::Running);
        assert_eq!(status.local_port, Some(1111));
        {
            let entry = &servers.entries.lock()["dev"];
            assert_eq!(entry.session_id.as_deref(), Some("s1"));
            assert!(!entry.busy);
            assert_eq!(entry.failures, 0);
        }

        // Second Ok while already Running → previous==Running → no info log.
        servers.finish_worker(
            "dev",
            Ok(Ready {
                port: 2222,
                session_id: "s2".to_string(),
                version: "10.6.6".to_string(),
            }),
        );
        assert_eq!(servers.status("dev").unwrap().local_port, Some(2222));

        // Err → failures++, Error status, backoff scheduled.
        servers.finish_worker("dev", Err("kaput".to_string()));
        {
            let entry = &servers.entries.lock()["dev"];
            assert_eq!(entry.failures, 1);
            assert!(entry.next_attempt > Instant::now());
        }
        let status = servers.status("dev").unwrap();
        assert_eq!(status.state, UiAutomatorState::Error);
        assert_eq!(status.message.as_deref(), Some("kaput"));
        assert!(status.local_port.is_some());
    }

    #[test]
    fn finish_worker_while_disabled_marks_disabled_and_tears_down() {
        let adb = adb_booted("dev");
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        insert_running(servers, "dev", 45680, "s");
        servers.set_enabled(false);

        // Err result while disabled → Disabled, no teardown needed.
        servers.finish_worker("dev", Err("late failure".to_string()));
        assert_eq!(
            servers.status("dev").unwrap().state,
            UiAutomatorState::Disabled
        );

        // Ok result while disabled → Disabled + best-effort teardown.
        servers.finish_worker(
            "dev",
            Ok(Ready {
                port: 45680,
                session_id: "s".to_string(),
                version: "v".to_string(),
            }),
        );
        assert_eq!(
            servers.status("dev").unwrap().state,
            UiAutomatorState::Disabled
        );
        assert!(servers.entries.lock()["dev"].session_id.is_none());
        assert!(wait_until(Duration::from_secs(5), || {
            adb.saw_request("am force-stop")
        }));
    }

    #[test]
    fn ensure_running_tolerates_entry_removal_before_port_record() {
        let adb = adb_booted("dev-remove-before-forward");
        let mock = MockUia2::start();
        adb.map_device_endpoint("tcp:6790", mock.addr());
        let servers = UiAutomatorServers::new(true);
        servers
            .entries
            .lock()
            .insert("dev-remove-before-forward".to_string(), Entry::new(true));
        REMOVE_ENTRY_BEFORE_FORWARD_RECORD
            .lock()
            .push("dev-remove-before-forward".to_string());

        let ready = servers
            .ensure_running("dev-remove-before-forward")
            .expect("the worker itself can finish after the entry is removed");
        assert_eq!(ready.version, "10.6.6");
        assert!(servers.status("dev-remove-before-forward").is_none());
    }

    // ---------- reconcile ----------

    #[test]
    fn reconcile_brings_up_due_device_through_mock_server() {
        let adb = adb_booted("dev");
        let mock = MockUia2::start();
        adb.map_device_endpoint("tcp:6790", mock.addr());
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));

        servers.reconcile(&["dev".to_string()]);
        assert!(wait_until(Duration::from_secs(15), || {
            servers
                .status("dev")
                .is_some_and(|s| s.state == UiAutomatorState::Running)
        }));
        // Boot probe + status + session + source probe all hit the mock.
        assert!(mock.hits("/status") >= 1);
        assert!(mock.hits("/session") >= 1);
        assert!(mock.hits("/source") >= 1);
        assert!(adb.saw_request("forward"));
    }

    #[test]
    fn reconcile_removes_vanished_devices_and_skips_busy() {
        let adb = adb_booted("dev");
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        insert_running(servers, "dev", 45681, "s");
        // A busy entry for an online device is not scheduled.
        {
            let mut entries = servers.entries.lock();
            let mut entry = Entry::new(true);
            entry.busy = true;
            entries.insert("busy".to_string(), entry);
        }

        servers.reconcile(&["busy".to_string()]);
        // "dev" vanished → entry dropped + async cleanup runs.
        assert!(servers.status("dev").is_none());
        assert!(wait_until(Duration::from_secs(5), || {
            adb.saw_request("am force-stop")
        }));
        // Busy entry untouched and still busy.
        assert!(servers.entries.lock()["busy"].busy);
    }

    #[test]
    fn reconcile_health_checks_running_entry_and_skips_source_probe() {
        let adb = adb_booted("dev");
        let mock = MockUia2::start();
        adb.map_device_endpoint("tcp:6790", mock.addr());
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        insert_running(servers, "dev", mock.port, "sess-1");
        // Age last_check beyond HEALTH_INTERVAL but keep last_source_probe
        // fresh → due for /status health check, deep probe skipped.
        {
            let mut entries = servers.entries.lock();
            let entry = entries.get_mut("dev").unwrap();
            entry.last_check = Instant::now()
                .checked_sub(HEALTH_INTERVAL + Duration::from_secs(1))
                .expect("test clock older than health interval");
            entry.last_source_probe = Some(Instant::now());
        }

        servers.reconcile(&["dev".to_string()]);
        assert!(wait_until(Duration::from_secs(15), || {
            mock.hits("/status") >= 1
        }));
        // was_running && !source_probe_due → healthy without /source call.
        assert_eq!(mock.hits("/source"), 0);
        assert_eq!(
            servers.status("dev").unwrap().state,
            UiAutomatorState::Running
        );
    }

    #[test]
    fn reconcile_ignores_not_due_entries() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        // Fresh Stopped entry with next_attempt in the future → not due.
        {
            let mut entries = servers.entries.lock();
            let mut entry = Entry::new(true);
            entry.next_attempt = Instant::now() + Duration::from_secs(3600);
            entries.insert("dev".to_string(), entry);
        }
        servers.reconcile(&["dev".to_string()]);
        std::thread::sleep(Duration::from_millis(100));
        assert!(!servers.entries.lock()["dev"].busy);
        assert_eq!(
            servers.status("dev").unwrap().state,
            UiAutomatorState::Stopped
        );
    }

    // ---------- ensure_running paths (via reconcile/finish_worker) ----------

    #[test]
    fn ensure_running_fresh_start_after_failed_probe() {
        let adb = adb_booted("dev");
        // APKs already installed → install_if_needed returns early.
        adb.on_shell(
            Some("dev"),
            "dumpsys package",
            ShellReply::text("versionName=10.6.6\npackage:/data/app/x.apk\n"),
        );
        let mock = MockUia2::start();
        // First /status (the have-forward probe happens only with a port, so
        // the first HTTP hit is wait_ready's poll): fail once, then succeed.
        mock.script(&[(500, "{}")]);
        adb.map_device_endpoint("tcp:6790", mock.addr());
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        servers
            .entries
            .lock()
            .insert("dev".to_string(), Entry::new(true));

        servers.reconcile(&["dev".to_string()]);
        assert!(wait_until(Duration::from_secs(20), || {
            servers
                .status("dev")
                .is_some_and(|s| s.state == UiAutomatorState::Running)
        }));
        // Fresh path went through Starting (no Installing — APKs present).
        assert!(mock.hits("/status") >= 2);
        assert!(mock.hits("/session") >= 1);
        // Instrumentation shell was spawned on the fake device. The shell
        // runs on a detached thread, so wait for its request instead of
        // racing the already-ready HTTP probe.
        assert!(wait_until(Duration::from_secs(5), || {
            adb.saw_request("am instrument")
        }));
    }

    #[test]
    fn ensure_running_marks_error_when_apk_download_fails() {
        let mut env = crate::testutil::EnvGuard::new();
        // Point HTTPS at a dead port → reqwest fails instantly.
        env.set("HTTPS_PROXY", "http://127.0.0.1:9");
        env.set("https_proxy", "http://127.0.0.1:9");
        let adb = adb_booted("dev");
        // Nothing installed → install path → ensure_apk → download fails.
        adb.on_shell(Some("dev"), "dumpsys package", ShellReply::text(""));
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        servers
            .entries
            .lock()
            .insert("dev".to_string(), Entry::new(true));

        servers.reconcile(&["dev".to_string()]);
        assert!(wait_until(Duration::from_secs(20), || {
            servers
                .status("dev")
                .is_some_and(|s| s.state == UiAutomatorState::Error)
        }));
        let status = servers.status("dev").unwrap();
        assert!(status.message.is_some());
        let entry = &servers.entries.lock()["dev"];
        assert_eq!(entry.failures, 1);
    }

    #[test]
    fn wait_for_boot_returns_ok_when_prop_is_one() {
        let _adb = adb_booted("dev");
        let mgr = AdbManager::new().unwrap();
        wait_for_boot(&mgr, "dev", &|| true).unwrap();
    }

    #[test]
    fn wait_for_boot_aborts_when_device_leaves() {
        let _adb = adb_booted("dev");
        let mgr = AdbManager::new().unwrap();
        // `still_present` false → the very first poll exits, no shell call,
        // no boot-timeout wait.
        let err = wait_for_boot(&mgr, "dev", &|| false).unwrap_err();
        assert!(err.contains("no longer connected"), "err: {err}");
    }

    #[test]
    fn free_local_port_returns_bindable_port() {
        let port = free_local_port().unwrap();
        assert!(port > 0);
        // The port is free right after allocation.
        std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
    }

    #[test]
    fn forward_succeeds_and_fails_when_proxy_cannot_bind() {
        let adb = adb_booted("dev");
        let mgr = AdbManager::new().unwrap();
        let port = free_local_port().unwrap();
        forward(&mgr, "dev", port).unwrap();
        assert!(adb.saw_request("host:forward"));
        // Occupy a port so the forward proxy cannot bind it → AdbResult err.
        let blocker = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let busy_port = blocker.local_addr().unwrap().port();
        assert!(forward(&mgr, "dev", busy_port).is_err());
    }

    #[test]
    fn adb_error_or_uses_message_or_fallback() {
        // `AdbResult::err` always sets `error`, so the `None` fallback arm is
        // unreachable through the real path — exercise it directly.
        assert_eq!(adb_error_or(Some("boom".to_string()), "fb"), "boom");
        assert_eq!(adb_error_or(None, "fb"), "fb");
    }

    #[test]
    fn free_local_port_err_formats_display_value() {
        // Binding an ephemeral loopback port essentially never fails, so the
        // `map_err` target is exercised directly with any `Display` value.
        assert_eq!(free_local_port_err("boom"), "no free local port: boom");
    }

    // ---------- HTTP helper edge cases ----------

    #[test]
    fn server_status_rejects_non_200_and_bad_json() {
        let mock = MockUia2::bare();
        mock.route("/status", 500, "{}");
        let err = server_status(mock.port).unwrap_err();
        assert!(err.contains("HTTP 500"), "unexpected: {err}");

        let mock = MockUia2::bare();
        mock.route("/status", 200, "not json");
        let err = server_status(mock.port).unwrap_err();
        assert!(err.contains("invalid JSON"), "unexpected: {err}");

        // ready:false surfaces as "server not ready".
        let mock = MockUia2::bare();
        mock.route("/status", 200, r#"{"value":{"ready":false}}"#);
        let err = server_status(mock.port).unwrap_err();
        assert_eq!(err, "server not ready");
    }

    #[test]
    fn parse_status_version_covers_defaults() {
        // No "value" wrapper → body itself is inspected.
        assert_eq!(
            parse_status_version(&json!({"ready": true, "build": {"version": "9.9"}})).unwrap(),
            "9.9"
        );
        // Missing build/version → bundled default.
        assert_eq!(
            parse_status_version(&json!({"value": {"ready": true}})).unwrap(),
            UIA2_SERVER_VERSION
        );
        // ready missing entirely → not false → proceeds.
        assert_eq!(
            parse_status_version(&json!({"value": {"build": {"version": "1.0"}}})).unwrap(),
            "1.0"
        );
    }

    #[test]
    fn create_session_classifies_failures() {
        // HTTP error status → error_message from body.
        let mock = MockUia2::bare();
        mock.route(
            "/session",
            500,
            r#"{"value":{"error":"unknown error","message":"boom happened"}}"#,
        );
        let err = create_session(mock.port).unwrap_err();
        assert!(err.contains("boom happened"), "unexpected: {err}");

        // 200 but no sessionId → missing-id error.
        let mock = MockUia2::bare();
        mock.route("/session", 200, r#"{"value":{}}"#);
        let err = create_session(mock.port).unwrap_err();
        assert!(err.contains("missing sessionId"), "unexpected: {err}");

        // Empty-string sessionId is filtered out too.
        let mock = MockUia2::bare();
        mock.route("/session", 200, r#"{"sessionId":""}"#);
        assert!(create_session(mock.port).is_err());

        // Unreachable port → transport error.
        assert!(create_session(1).is_err());
    }

    #[test]
    fn create_session_retry_gives_up_after_attempts() {
        let mock = MockUia2::bare();
        mock.route("/session", 500, r#"{"value":{"message":"still booting"}}"#);
        let err = create_session_retry(mock.port).unwrap_err();
        assert!(err.contains("still booting"), "unexpected: {err}");
        assert_eq!(mock.hits("/session"), 5);
    }

    #[test]
    fn source_works_classifies_probe_results() {
        // Healthy source → true.
        let mock = MockUia2::start();
        assert!(source_works(mock.port, "sess-1"));

        // Invalid session → false immediately (no retries).
        let mock = MockUia2::bare();
        mock.route(
            "/source",
            404,
            r#"{"value":{"error":"invalid session id","message":"gone"}}"#,
        );
        assert!(!source_works(mock.port, "old"));
        assert_eq!(mock.hits("/source"), 1);

        // Other errors → retried twice then false (~2s of sleeps).
        let mock = MockUia2::bare();
        mock.route("/source", 500, r#"{"value":{"message":"window busy"}}"#);
        assert!(!source_works(mock.port, "s"));
        assert_eq!(mock.hits("/source"), 3);
    }

    #[test]
    fn error_message_prefers_message_then_error_then_default() {
        assert_eq!(
            error_message(&json!({"value": {"message": "m1", "error": "e1"}})),
            "m1"
        );
        assert_eq!(error_message(&json!({"value": {"error": "e2"}})), "e2");
        assert_eq!(error_message(&json!({})), "unknown error");
        // No "value" wrapper → body fields used directly.
        assert_eq!(error_message(&json!({"message": "top"})), "top");
    }

    #[test]
    fn is_invalid_session_only_for_bare_404s() {
        let inv = json!({"value": {"error": "invalid session id"}});
        assert!(is_invalid_session(404, &inv));
        // Missing/empty error on 404 also counts as stale session.
        assert!(is_invalid_session(404, &json!({"value": {}})));
        assert!(is_invalid_session(404, &json!({"value": {"error": ""}})));
        assert!(!is_invalid_session(
            404,
            &json!({"value": {"error": "other"}})
        ));
        assert!(!is_invalid_session(500, &inv));
        assert!(!is_invalid_session(200, &inv));
    }

    #[test]
    fn parse_source_response_covers_missing_value() {
        let err = parse_source_response(200, json!({"value": 42})).unwrap_err();
        assert!(matches!(err, SourceError::Other(_)));
        let err = parse_source_response(200, json!({})).unwrap_err();
        assert!(matches!(err, SourceError::Other(_)));
        // Non-invalid 404 → Other with HTTP status + message.
        let err = parse_source_response(
            404,
            json!({"value": {"error": "no such thing", "message": "missing"}}),
        )
        .unwrap_err();
        assert!(
            matches!(err, SourceError::Other(ref m) if m.contains("HTTP 404") && m.contains("missing")),
            "unexpected: {err:?}"
        );
    }

    #[test]
    fn touch_actions_builds_w3c_payload() {
        let tap = touch_actions(10, 20, 10, 20, 0);
        assert!(tap.contains(r#""x":10,"y":20"#), "unexpected: {tap}");
        assert!(tap.contains(r#""pointerType":"touch""#));
        assert!(tap.contains(r#""duration":0"#));
        let swipe = touch_actions(1, 2, 3, 4, 500);
        assert!(swipe.contains(r#""duration":500,"x":3,"y":4"#));
    }

    #[test]
    fn post_actions_classifies_results() {
        // Success.
        let mock = MockUia2::bare();
        mock.route("/actions", 200, "{}");
        assert!(post_actions(mock.port, "s", "{}").is_ok());

        // Invalid session.
        let mock = MockUia2::bare();
        mock.route(
            "/actions",
            404,
            r#"{"value":{"error":"invalid session id"}}"#,
        );
        assert!(matches!(
            post_actions(mock.port, "s", "{}"),
            Err(SourceError::InvalidSession)
        ));

        // Other HTTP error.
        let mock = MockUia2::bare();
        mock.route("/actions", 500, r#"{"value":{"message":"denied"}}"#);
        let err = post_actions(mock.port, "s", "{}").unwrap_err();
        assert!(matches!(err, SourceError::Other(_)));

        // Transport error.
        assert!(matches!(
            post_actions(1, "s", "{}"),
            Err(SourceError::Other(_))
        ));
    }

    #[test]
    fn fetch_screenshot_decodes_and_classifies() {
        // Valid base64 → bytes.
        let mock = MockUia2::bare();
        mock.route("/screenshot", 200, r#"{"value":"aGVsbG8="}"#);
        assert_eq!(
            fetch_screenshot(mock.port, "s").ok().as_deref(),
            Some(b"hello".as_slice())
        );

        // Missing value.
        let mock = MockUia2::bare();
        mock.route("/screenshot", 200, r#"{"value":123}"#);
        let err = fetch_screenshot(mock.port, "s").unwrap_err();
        assert!(matches!(err, SourceError::Other(_)));

        // Invalid base64.
        let mock = MockUia2::bare();
        mock.route("/screenshot", 200, r#"{"value":"!!!"}"#);
        let err = fetch_screenshot(mock.port, "s").unwrap_err();
        assert!(matches!(err, SourceError::Other(_)));

        // Invalid session.
        let mock = MockUia2::bare();
        mock.route(
            "/screenshot",
            404,
            r#"{"value":{"error":"invalid session id"}}"#,
        );
        assert!(matches!(
            fetch_screenshot(mock.port, "s"),
            Err(SourceError::InvalidSession)
        ));

        // Other HTTP error + transport error.
        let mock = MockUia2::bare();
        mock.route("/screenshot", 500, r#"{"value":{"message":"no"}}"#);
        assert!(matches!(
            fetch_screenshot(mock.port, "s"),
            Err(SourceError::Other(_))
        ));
        assert!(matches!(
            fetch_screenshot(1, "s"),
            Err(SourceError::Other(_))
        ));
    }

    #[test]
    fn stop_device_server_runs_force_stop_and_forward_remove() {
        let adb = adb_booted("dev");
        let mgr = AdbManager::new().unwrap();
        stop_device_server(&mgr, "dev", Some(45682));
        assert!(adb.saw_request("am force-stop"));
        assert!(adb.saw_request("killforward"));

        // force-stop failure is only logged.
        adb.clear_shell_rules();
        adb.on_shell(
            Some("dev"),
            "am force-stop",
            ShellReply::fail("no such package"),
        );
        stop_device_server(&mgr, "dev", None);
        assert!(adb.saw_request("am force-stop"));
    }

    // ---------- install helpers ----------

    #[test]
    fn parse_version_name_ignores_empty() {
        assert_eq!(parse_version_name("versionName=\n"), None);
        assert_eq!(
            parse_version_name("  versionName= 10.6.6 \n"),
            Some("10.6.6")
        );
    }

    #[test]
    fn install_if_needed_returns_early_when_apks_present() {
        let adb = adb_booted("dev");
        adb.on_shell(
            Some("dev"),
            "dumpsys package",
            ShellReply::text("versionName=10.6.6\npackage:/data/app/t.apk\n"),
        );
        let mgr = AdbManager::new().unwrap();
        let mut called = false;
        install_if_needed(&mgr, "dev", &mut || called = true).unwrap();
        assert!(!called, "on_install must not fire when APKs are present");
    }

    #[test]
    fn install_if_needed_surfaces_install_failure() {
        let adb = adb_booted("dev");
        adb.on_shell(Some("dev"), "dumpsys package", ShellReply::text(""));
        adb.on_shell(
            Some("dev"),
            "pm install",
            ShellReply::text("Failure [INSTALL_FAILED]"),
        );
        let mgr = AdbManager::new().unwrap();
        let mut called = false;
        let err = install_if_needed(&mgr, "dev", &mut || called = true).unwrap_err();
        assert!(called, "on_install must fire before the install attempt");
        assert!(err.contains("install"), "unexpected: {err}");
    }

    #[test]
    fn install_if_needed_surfaces_test_apk_install_failure() {
        let adb = adb_booted("dev");
        // Nothing installed → both APKs install; only the test APK's
        // `pm install` fails. Rules are first-match-wins, so the
        // asset-specific rule must precede the generic `pm install` one —
        // `uia2-server-test.apk` never appears in the server APK's command.
        adb.on_shell(Some("dev"), "dumpsys package", ShellReply::text(""));
        adb.on_shell(
            Some("dev"),
            "uia2-server-test.apk",
            ShellReply::text("Failure [INSTALL_FAILED]"),
        );
        adb.on_shell(Some("dev"), "pm install", ShellReply::text("Success"));
        let mgr = AdbManager::new().unwrap();
        let err = install_if_needed(&mgr, "dev", &mut || {}).unwrap_err();
        assert!(err.contains("uia2-server-test.apk"), "unexpected: {err}");
        // The server APK installed fine before the test APK failed.
        assert!(adb.pushed_file("/data/local/tmp/uia2-server.apk").is_some());
    }

    #[test]
    fn install_if_needed_surfaces_server_apk_ensure_failure() {
        // Nothing installed → proceeds to `ensure_apk(SERVER_ASSET)`; the
        // thread-local hook makes that call fail so the first `?` arm is hit.
        let adb = adb_booted("dev");
        adb.on_shell(Some("dev"), "dumpsys package", ShellReply::text(""));
        FAIL_ENSURE_APK_ASSET.with(|c| c.set(Some(SERVER_ASSET)));
        let err = install_if_needed(&AdbManager::new().unwrap(), "dev", &mut || {}).unwrap_err();
        assert!(
            err.contains("injected ensure_apk failure"),
            "unexpected: {err}"
        );
    }

    #[test]
    fn install_if_needed_surfaces_test_apk_ensure_failure() {
        // Server APK materializes fine; only the test APK's `ensure_apk`
        // fails → the second `?` arm is hit.
        let adb = adb_booted("dev");
        adb.on_shell(Some("dev"), "dumpsys package", ShellReply::text(""));
        FAIL_ENSURE_APK_ASSET.with(|c| c.set(Some(TEST_ASSET)));
        let err = install_if_needed(&AdbManager::new().unwrap(), "dev", &mut || {}).unwrap_err();
        assert!(
            err.contains("injected ensure_apk failure"),
            "unexpected: {err}"
        );
    }

    #[test]
    fn ensure_apk_seeds_fake_apk_in_tests() {
        // Test builds never touch the network: ensure_apk materializes a
        // deterministic fake APK in the per-process cache dir, which
        // `download_cached` accepts via its validated-cache early return.
        let asset = format!("probe-{}.apk", uuid::Uuid::new_v4());
        let path = ensure_apk(&asset, "00").unwrap();
        assert!(path.exists(), "fake apk missing at {}", path.display());
        assert_eq!(std::fs::read(&path).unwrap().as_slice(), FAKE_APK_BODY);
    }

    #[test]
    fn seed_fake_apk_surfaces_dir_creation_failure() {
        // Parent path is an existing FILE → `create_dir_all` fails → the
        // `map_err` + `?` arms are exercised for real.
        let file = std::env::temp_dir().join(format!("seed-fail-{}", std::process::id()));
        std::fs::write(&file, b"x").unwrap();
        let bad = file.join("apk");
        let err = seed_fake_apk(&bad).unwrap_err();
        assert!(err.contains("test apk dir"), "unexpected: {err}");
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn seed_fake_apk_surfaces_write_failure() {
        // `path` is an existing DIRECTORY → parent creates fine but
        // `fs::write` fails → the `map_err` arm is exercised for real.
        let dir = std::env::temp_dir().join(format!("seed-write-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let err = seed_fake_apk(&dir).unwrap_err();
        assert!(err.contains("test apk write"), "unexpected: {err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_apk_pushes_installs_and_cleans_up() {
        let adb = adb_booted("dev");
        adb.on_shell(Some("dev"), "pm install", ShellReply::text("Success"));
        let local = std::env::temp_dir().join("fake_uia2.apk");
        std::fs::write(&local, b"fake-apk-bytes").unwrap();
        let mgr = AdbManager::new().unwrap();
        install_apk(&mgr, "dev", &local, "uia2-test.apk").unwrap();
        assert_eq!(
            adb.pushed_file("/data/local/tmp/uia2-test.apk").as_deref(),
            Some(b"fake-apk-bytes".as_slice())
        );
        assert!(adb.saw_request("rm -f"));
        let _ = std::fs::remove_file(&local);
    }

    #[test]
    fn install_apk_retries_flags_and_reports_failure() {
        let adb = adb_booted("dev");
        // Both flag sets fail → error includes trimmed output.
        adb.on_shell(
            Some("dev"),
            "pm install",
            ShellReply::text("Failure [INSTALL_FAILED]"),
        );
        let local = std::env::temp_dir().join("fake_uia2_fail.apk");
        std::fs::write(&local, b"x").unwrap();
        let mgr = AdbManager::new().unwrap();
        let err = install_apk(&mgr, "dev", &local, "uia2-fail.apk").unwrap_err();
        assert!(
            err.contains("install uia2-fail.apk failed"),
            "unexpected: {err}"
        );
        // Two install attempts (one per flag set) + the rm.
        assert!(adb.saw_request("pm install -r -t -g"));
        // The fallback drops `-g`, so the second command has `-t ` before the path.
        assert!(adb.saw_request("pm install -r -t /data"));
        let _ = std::fs::remove_file(&local);
    }

    #[test]
    fn install_apk_surfaces_push_failure() {
        let _adb = adb_booted("dev");
        let missing = std::path::Path::new("/definitely/not/here.apk");
        let mgr = AdbManager::new().unwrap();
        let err = install_apk(&mgr, "dev", missing, "x.apk").unwrap_err();
        assert_ne!(err, "");
    }

    #[test]
    fn start_instrumentation_spawns_shell_thread() {
        let adb = adb_booted("dev");
        let mgr = AdbManager::new().unwrap();
        start_instrumentation(&mgr, "dev").unwrap();
        // The detached thread runs `am instrument -w ...` against FakeAdb.
        assert!(wait_until(Duration::from_secs(5), || {
            adb.saw_request("am instrument")
        }));
        // Force-stop of both packages was issued first.
        assert!(adb.saw_request("am force-stop"));
    }

    #[test]
    fn start_instrumentation_surfaces_spawn_failure() {
        // The armed `spawn_worker_thread` fails → the `map_err` + `?` arms on
        // the spawn result are exercised for real.
        let adb = adb_booted("dev");
        let mgr = AdbManager::new().unwrap();
        fail_next_thread_spawn();
        let err = start_instrumentation(&mgr, "dev").unwrap_err();
        assert!(
            err.contains("failed to spawn instrumentation thread"),
            "unexpected: {err}"
        );
        // The force-stop shell still ran before the spawn attempt.
        assert!(adb.saw_request("am force-stop"));
    }

    #[test]
    fn wait_ready_returns_version_once_status_ok() {
        let mock = MockUia2::start();
        assert_eq!(wait_ready(mock.port, &|| true).unwrap(), "10.6.6");
    }

    // ---------- session_call paths ----------

    #[test]
    fn session_call_returns_none_without_running_session() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        assert_eq!(servers.page_source(Some("dev")), None);
        assert_eq!(servers.tap(Some("dev"), 1, 1), None);
        assert_eq!(servers.swipe(Some("dev"), 0, 0, 1, 1, 100), None);
        assert_eq!(servers.screenshot(Some("dev")), None);

        // Disabled registry → None even with a Running entry.
        let off: &'static UiAutomatorServers = Box::leak(Box::new(UiAutomatorServers::new(false)));
        insert_running(off, "dev", 1, "s");
        assert_eq!(off.page_source(Some("dev")), None);
    }

    #[test]
    fn running_session_picks_single_entry_or_named() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        // Stopped entry → not Running → None.
        servers
            .entries
            .lock()
            .insert("dev".to_string(), Entry::new(true));
        assert_eq!(servers.page_source(None), None);

        // Two Running entries + serial None → ambiguous → None.
        let mock = MockUia2::start();
        insert_running(servers, "a", mock.port, "s1");
        insert_running(servers, "b", mock.port, "s2");
        assert_eq!(servers.page_source(None), None);
        // Named serial resolves.
        assert_eq!(
            servers.page_source(Some("a")).as_deref(),
            Some("<hierarchy/>")
        );

        // Missing port or session → None.
        {
            let mut entries = servers.entries.lock();
            entries.get_mut("a").unwrap().port = None;
        }
        assert_eq!(servers.page_source(Some("a")), None);
        insert_running(servers, "a", mock.port, "s1");
        servers.entries.lock().get_mut("a").unwrap().session_id = None;
        assert_eq!(servers.page_source(Some("a")), None);
    }

    #[test]
    fn session_call_retries_once_on_invalid_session() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        let mock = MockUia2::start();
        insert_running(servers, "dev", mock.port, "old-session");
        // Request order: GET /source (404 invalid) → POST /session (new id)
        // → GET /source (200).
        mock.script(&[
            (
                404,
                r#"{"value":{"error":"invalid session id","message":"gone"}}"#,
            ),
            (200, r#"{"sessionId":"fresh","value":{}}"#),
            (200, r#"{"value":"<hierarchy>new</hierarchy>"}"#),
        ]);

        let xml = servers.page_source(Some("dev"));
        assert_eq!(xml.as_deref(), Some("<hierarchy>new</hierarchy>"));
        // Session id was refreshed in the entry.
        assert_eq!(
            servers.entries.lock()["dev"].session_id.as_deref(),
            Some("fresh")
        );
        assert_eq!(
            servers.status("dev").unwrap().state,
            UiAutomatorState::Running
        );
    }

    #[test]
    fn session_call_tolerates_entry_removal_during_session_refresh() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        let mock = MockUia2::start();
        insert_running(servers, "dev", mock.port, "old");
        mock.script(&[(200, r#"{"sessionId":"fresh","value":{}}"#)]);
        let first = std::cell::Cell::new(true);

        let result = servers.session_call(Some("dev"), |_port, session| {
            if first.replace(false) {
                servers.entries.lock().remove("dev");
                Err(SourceError::InvalidSession)
            } else {
                Ok(session.to_string())
            }
        });

        assert_eq!(result.as_deref(), Some("fresh"));
        assert!(servers.status("dev").is_none());
    }

    #[test]
    fn session_call_marks_failed_when_session_cannot_be_recreated() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        let mock = MockUia2::start();
        insert_running(servers, "dev", mock.port, "old");
        // /source → invalid session; /session → 500 → mark_failed.
        mock.script(&[
            (404, r#"{"value":{"error":"invalid session id"}}"#),
            (500, r#"{"value":{"message":"no ui"}}"#),
        ]);
        assert_eq!(servers.page_source(Some("dev")), None);
        let status = servers.status("dev").unwrap();
        assert_eq!(status.state, UiAutomatorState::Error);
        assert!(servers.entries.lock()["dev"].session_id.is_none());
    }

    #[test]
    fn session_call_marks_failed_when_retry_session_invalid() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        let mock = MockUia2::start();
        insert_running(servers, "dev", mock.port, "old");
        // source invalid → new session → source invalid again → mark_failed.
        mock.script(&[
            (404, r#"{"value":{"error":"invalid session id"}}"#),
            (200, r#"{"sessionId":"fresh","value":{}}"#),
            (404, r#"{"value":{"error":"invalid session id"}}"#),
        ]);
        assert_eq!(servers.page_source(Some("dev")), None);
        let status = servers.status("dev").unwrap();
        assert_eq!(status.state, UiAutomatorState::Error);
        assert_eq!(
            status.message.as_deref(),
            Some("session rejected by server")
        );
    }

    #[test]
    fn session_call_marks_failed_on_other_errors() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        let mock = MockUia2::bare();
        mock.route("/source", 500, r#"{"value":{"message":"wedged"}}"#);
        insert_running(servers, "dev", mock.port, "s");
        assert_eq!(servers.page_source(Some("dev")), None);
        let status = servers.status("dev").unwrap();
        assert_eq!(status.state, UiAutomatorState::Error);
        assert!(status.message.unwrap().contains("wedged"));
    }

    #[test]
    fn tap_swipe_screenshot_use_session_endpoints() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        let mock = MockUia2::start();
        insert_running(servers, "dev", mock.port, "sess-1");

        assert!(servers.tap(Some("dev"), 10, 20).is_some());
        assert!(servers.swipe(Some("dev"), 0, 0, 100, 100, 250).is_some());
        assert_eq!(servers.screenshot(Some("dev")).unwrap(), b"hello");
        assert!(mock.hits("/actions") >= 2);
        assert!(mock.hits("/screenshot") >= 1);
    }

    #[test]
    fn session_call_retries_actions_on_invalid_session() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        let mock = MockUia2::start();
        insert_running(servers, "dev", mock.port, "old");
        // POST actions → 404 invalid → POST /session → POST actions → 200.
        mock.script(&[
            (404, r#"{"value":{"error":"invalid session id"}}"#),
            (200, r#"{"sessionId":"fresh","value":{}}"#),
            (200, "{}"),
        ]);
        assert!(servers.tap(Some("dev"), 1, 1).is_some());
        assert_eq!(
            servers.entries.lock()["dev"].session_id.as_deref(),
            Some("fresh")
        );
    }

    // ---------- small helpers / parsers ----------

    #[test]
    fn is_invalid_session_classification() {
        let invalid = json!({"value": {"error": "invalid session id"}});
        assert!(is_invalid_session(404, &invalid));
        // 404 with no error payload also means stale session.
        assert!(is_invalid_session(404, &json!({"value": {}})));
        assert!(is_invalid_session(404, &json!({})));
        // Other 404s and non-404s are real failures.
        assert!(!is_invalid_session(
            404,
            &json!({"value": {"error": "no such window"}})
        ));
        assert!(!is_invalid_session(500, &invalid));
        assert!(!is_invalid_session(200, &invalid));
    }

    #[test]
    fn error_message_prefers_message_then_error_then_fallback() {
        assert_eq!(error_message(&json!({"value": {"message": "m1"}})), "m1");
        assert_eq!(error_message(&json!({"value": {"error": "e1"}})), "e1");
        // No "value" wrapper → look at top level.
        assert_eq!(error_message(&json!({"message": "top"})), "top");
        assert_eq!(error_message(&json!({"value": {}})), "unknown error");
        assert_eq!(error_message(&json!({})), "unknown error");
    }

    #[test]
    fn parse_source_response_edge_shapes() {
        // 200 with non-string value → Other("missing XML value").
        let err = parse_source_response(200, json!({"value": 42}));
        assert!(matches!(err, Err(SourceError::Other(ref m)) if m.contains("missing XML")));
        let err = parse_source_response(200, json!({}));
        assert!(matches!(err, Err(SourceError::Other(_))));
        // 404 with unrelated error → Other, not InvalidSession.
        let err =
            parse_source_response(404, json!({"value": {"error": "other", "message": "gone"}}));
        assert!(matches!(err, Err(SourceError::Other(ref m)) if m.contains("gone")));
    }

    #[test]
    fn touch_actions_payload_contains_gesture_steps() {
        let actions = touch_actions(1, 2, 3, 4, 250);
        for needle in [
            "pointerMove",
            "pointerDown",
            "pointerUp",
            "\"x\":1",
            "\"x\":3",
            "\"duration\":250",
            "viewport",
        ] {
            assert!(actions.contains(needle), "missing {needle} in {actions}");
        }
    }

    #[test]
    fn json_body_rejects_invalid_json() {
        let port = mock_server(200, "this is not json");
        let response = uia2_http::request(port, "GET", "/x", None, Duration::from_secs(2)).unwrap();
        let err = json_body(&response).unwrap_err();
        assert!(err.contains("invalid JSON"), "err: {err}");
    }

    #[test]
    fn server_status_surfaces_http_and_readiness_errors() {
        let port = mock_server(500, "{}");
        let err = server_status(port).unwrap_err();
        assert!(err.contains("/status returned HTTP 500"), "err: {err}");

        let port = mock_server(200, "not json");
        assert!(server_status(port).unwrap_err().contains("invalid JSON"));

        let port = mock_server(200, r#"{"value":{"ready":false}}"#);
        assert_eq!(server_status(port).unwrap_err(), "server not ready");

        // No explicit build version → bundled version is assumed.
        let port = mock_server(200, r#"{"value":{"ready":true}}"#);
        assert_eq!(server_status(port).unwrap(), UIA2_SERVER_VERSION);
        let port = mock_server(200, r#"{"value":{"build":{"version":"9.9.9"}}}"#);
        assert_eq!(server_status(port).unwrap(), "9.9.9");
    }

    #[test]
    fn create_session_surfaces_http_error_and_missing_id() {
        let port = mock_server(500, r#"{"value":{"message":"boom"}}"#);
        let err = create_session(port).unwrap_err();
        assert!(
            err.contains("create session failed (HTTP 500)"),
            "err: {err}"
        );
        assert!(err.contains("boom"), "err: {err}");

        // 200 but no sessionId anywhere → missing sessionId error.
        let port = mock_server(200, r#"{"value":{}}"#);
        assert_eq!(
            create_session(port).unwrap_err(),
            "create session: missing sessionId"
        );
        // Empty sessionId is filtered out too.
        let port = mock_server(200, r#"{"sessionId":""}"#);
        assert_eq!(
            create_session(port).unwrap_err(),
            "create session: missing sessionId"
        );
    }

    #[test]
    fn fetch_source_and_screenshot_classify_responses() {
        // fetch_source: invalid JSON body → Other.
        let port = mock_server(200, "garbage{");
        assert!(matches!(
            fetch_source(port, "s"),
            Err(SourceError::Other(_))
        ));

        // fetch_screenshot: happy path, missing value, bad base64,
        // invalid session, generic failure, invalid JSON.
        let port = mock_server(200, r#"{"value":"aGVsbG8="}"#);
        assert_eq!(fetch_screenshot(port, "s").unwrap(), b"hello");
        let port = mock_server(200, r#"{"value":{}}"#);
        assert!(matches!(
            fetch_screenshot(port, "s"),
            Err(SourceError::Other(ref m)) if m.contains("missing base64")
        ));
        let port = mock_server(200, r#"{"value":"%%%not-base64%%%"}"#);
        assert!(matches!(
            fetch_screenshot(port, "s"),
            Err(SourceError::Other(ref m)) if m.contains("base64 decode")
        ));
        let port = mock_server(404, r#"{"value":{"error":"invalid session id"}}"#);
        assert!(matches!(
            fetch_screenshot(port, "s"),
            Err(SourceError::InvalidSession)
        ));
        let port = mock_server(500, r#"{"value":{"message":"kaput"}}"#);
        assert!(matches!(
            fetch_screenshot(port, "s"),
            Err(SourceError::Other(ref m)) if m.contains("screenshot failed") && m.contains("kaput")
        ));
        let port = mock_server(200, "not json");
        assert!(matches!(
            fetch_screenshot(port, "s"),
            Err(SourceError::Other(_))
        ));
    }

    #[test]
    fn post_actions_classifies_responses() {
        let port = mock_server(200, "{}");
        assert!(post_actions(port, "s", "{}").is_ok());
        let port = mock_server(404, r#"{"value":{"error":"invalid session id"}}"#);
        assert!(matches!(
            post_actions(port, "s", "{}"),
            Err(SourceError::InvalidSession)
        ));
        // 404 without an error string is still a stale session.
        let port = mock_server(404, r#"{"value":{}}"#);
        assert!(matches!(
            post_actions(port, "s", "{}"),
            Err(SourceError::InvalidSession)
        ));
        let port = mock_server(404, r#"{"value":{"error":"no window"}}"#);
        assert!(matches!(
            post_actions(port, "s", "{}"),
            Err(SourceError::Other(ref m)) if m.contains("actions failed")
        ));
        let port = mock_server(500, r#"{"value":{"message":"bad"}}"#);
        assert!(matches!(
            post_actions(port, "s", "{}"),
            Err(SourceError::Other(ref m)) if m.contains("bad")
        ));
        let port = mock_server(500, "not json");
        assert!(matches!(
            post_actions(port, "s", "{}"),
            Err(SourceError::Other(_))
        ));
    }

    #[test]
    fn forward_fails_when_local_port_is_occupied() {
        let _adb = adb_booted("dev");
        // Occupy the would-be local port so the fake adb's proxy bind fails.
        let blocker = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = blocker.local_addr().unwrap().port();
        let err = forward(&AdbManager::new().unwrap(), "dev", port).unwrap_err();
        assert_ne!(err, "");
    }

    #[test]
    fn install_apk_reports_push_and_pm_failures() {
        let adb = adb_booted("dev");
        // Missing local file → push fails before any shell call.
        let missing = std::path::Path::new("/definitely/not/here.apk");
        let err = install_apk(&AdbManager::new().unwrap(), "dev", missing, "x.apk").unwrap_err();
        assert!(!err.is_empty(), "err: {err}");

        // pm install never reports Success → Err after both flag attempts.
        let tmp = tempfile::tempdir().unwrap();
        let apk = tmp.path().join("fake.apk");
        std::fs::write(&apk, b"apk-bytes").unwrap();
        adb.on_shell(
            Some("dev"),
            "pm install",
            ShellReply::text("Failure [INSTALL_FAILED_OLDER_SDK]"),
        );
        let err = install_apk(&AdbManager::new().unwrap(), "dev", &apk, "x.apk").unwrap_err();
        assert!(err.contains("install x.apk failed"), "err: {err}");
        assert!(err.contains("INSTALL_FAILED_OLDER_SDK"), "err: {err}");
        assert!(adb.saw_request("rm -f"));
    }

    #[test]
    fn install_apk_retries_without_grant_flag() {
        let adb = adb_booted("dev");
        // -g variant fails, plain variant succeeds → exercises the fallback.
        adb.on_shell(
            Some("dev"),
            "pm install -r -t -g",
            ShellReply::text("Failure [not granted]"),
        );
        adb.on_shell(
            Some("dev"),
            "pm install -r -t /",
            ShellReply::text("Success"),
        );
        let tmp = tempfile::tempdir().unwrap();
        let apk = tmp.path().join("fake.apk");
        std::fs::write(&apk, b"apk-bytes").unwrap();
        install_apk(&AdbManager::new().unwrap(), "dev", &apk, "x.apk").unwrap();
    }

    #[test]
    fn install_if_needed_early_return_and_partial_install() {
        let adb = adb_booted("dev");
        // Everything already at the right version → no install work.
        adb.on_shell(
            Some("dev"),
            "dumpsys package",
            ShellReply::text("versionName=10.6.6\npackage:/data/app/x/base.apk\n"),
        );
        let mut installed = false;
        install_if_needed(&AdbManager::new().unwrap(), "dev", &mut || installed = true).unwrap();
        assert!(
            !installed,
            "on_install must not run when both APKs are present"
        );
        assert!(!adb.saw_request("pm install"));

        // Server OK but test APK missing → only the test APK is installed.
        // Rules are first-match-wins, so reset before re-registering.
        adb.clear_shell_rules();
        adb.on_shell(
            Some("dev"),
            "dumpsys package",
            ShellReply::text("versionName=10.6.6\n"),
        );
        adb.on_shell(Some("dev"), "pm install", ShellReply::text("Success"));
        let mut installed = false;
        install_if_needed(&AdbManager::new().unwrap(), "dev", &mut || installed = true).unwrap();
        assert!(installed);
        // No uninstalls: the installed server version already matches.
        assert!(!adb.saw_request("uninstall"));
    }

    #[test]
    fn install_if_needed_wrong_version_uninstalls_both_apks() {
        let adb = adb_booted("dev");
        adb.on_shell(
            Some("dev"),
            "dumpsys package",
            ShellReply::text("versionName=9.9.9\npackage:/data/app/x/base.apk\n"),
        );
        adb.on_shell(Some("dev"), "pm install", ShellReply::text("Success"));
        let mut installed = false;
        install_if_needed(&AdbManager::new().unwrap(), "dev", &mut || installed = true).unwrap();
        assert!(installed);
        // Both packages were uninstalled before reinstalling.
        assert!(adb.saw_request("uninstall"));
        // Both APKs pushed + installed.
        assert!(adb.pushed_file("/data/local/tmp/uia2-server.apk").is_some());
        assert!(
            adb.pushed_file("/data/local/tmp/uia2-server-test.apk")
                .is_some()
        );
    }

    #[test]
    fn ensure_running_reuses_healthy_server_without_reinstall() {
        let adb = adb_booted("dev");
        let mock = MockUia2::start();
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        // Running entry with fresh deep probe → reuse, no install, no boot wait.
        insert_running(servers, "dev", mock.port, "sess-1");
        {
            let mut entries = servers.entries.lock();
            let entry = entries.get_mut("dev").unwrap();
            entry.last_source_probe = Some(Instant::now());
        }
        let ready = servers.ensure_running("dev").unwrap();
        assert_eq!(ready.port, mock.port);
        assert_eq!(ready.session_id, "sess-1");
        // /status probed once, /source skipped (probe not due), no installs.
        assert!(mock.hits("/status") >= 1);
        assert_eq!(mock.hits("/source"), 0);
        assert!(!adb.saw_request("pm install"));
    }

    #[test]
    fn ensure_running_deep_probes_and_reuses_when_source_works() {
        let adb = adb_booted("dev");
        let mock = MockUia2::start();
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        insert_running(servers, "dev", mock.port, "sess-1");
        // last_source_probe stays None → probe due → /source must answer 200.
        let ready = servers.ensure_running("dev").unwrap();
        assert_eq!(ready.session_id, "sess-1");
        assert!(mock.hits("/source") >= 1);
        assert!(!adb.saw_request("pm install"));
    }

    #[test]
    fn ensure_running_recreates_session_when_entry_lacks_one() {
        let _adb = adb_booted("dev");
        let mock = MockUia2::start();
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        // Running entry, port remembered, no session id → create_session_retry.
        let mut entries = servers.entries.lock();
        let mut entry = Entry::new(true);
        entry.status.state = UiAutomatorState::Running;
        entry.port = Some(mock.port);
        entry.last_source_probe = Some(Instant::now());
        entries.insert("dev".to_string(), entry);
        drop(entries);
        let ready = servers.ensure_running("dev").unwrap();
        assert_eq!(ready.session_id, "sess-1");
        assert!(mock.hits("/session") >= 1);
    }

    #[test]
    fn ensure_running_restarts_stale_server_when_source_probe_fails() {
        let adb = adb_booted("dev");
        adb.on_shell(Some("dev"), "dumpsys package", ShellReply::text(""));
        adb.on_shell(Some("dev"), "pm install", ShellReply::text("Success"));
        // Bare mock: /source always 500s → the reused server is stale.
        // Route order matters — "/source" is listed before "/session" so
        // /session/:id/source hits the failing route, not the session one.
        let mock = MockUia2::bare();
        mock.route(
            "/status",
            200,
            r#"{"value":{"ready":true,"build":{"version":"10.6.6"}}}"#,
        );
        mock.route("/source", 500, r#"{"value":{"message":"wedged"}}"#);
        mock.route("/session", 200, r#"{"sessionId":"sess-1","value":{}}"#);
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        insert_running(servers, "dev", mock.port, "sess-1");
        let ready = servers.ensure_running("dev").unwrap();
        assert_eq!(ready.port, mock.port);
        // Stale server was force-stopped, APKs installed, instrumentation
        // started and a fresh session opened on the same port.
        assert!(adb.saw_request("am force-stop"));
        assert!(adb.saw_request("pm install"));
        // The `am instrument -w` shell runs on a detached thread.
        assert!(wait_until(Duration::from_secs(5), || {
            adb.saw_request("am instrument")
        }));
        assert!(mock.hits("/session") >= 1);
    }

    #[test]
    fn ensure_running_restarts_when_session_create_keeps_failing() {
        let adb = adb_booted("dev");
        adb.on_shell(Some("dev"), "dumpsys package", ShellReply::text(""));
        adb.on_shell(Some("dev"), "pm install", ShellReply::text("Success"));
        let mock = MockUia2::start();
        // First create_session_retry (reuse probe) burns 5 scripted 500s on
        // /session only; /status stays on its happy-path route and the
        // post-install retry falls through to the /session route.
        mock.script_for(
            "/session",
            &[
                (500, r#"{"value":{"message":"no uia"}}"#),
                (500, r#"{"value":{"message":"no uia"}}"#),
                (500, r#"{"value":{"message":"no uia"}}"#),
                (500, r#"{"value":{"message":"no uia"}}"#),
                (500, r#"{"value":{"message":"no uia"}}"#),
            ],
        );
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        // Running entry but session_id cleared → reuse attempt creates one.
        let mut entries = servers.entries.lock();
        let mut entry = Entry::new(true);
        entry.status.state = UiAutomatorState::Running;
        entry.port = Some(mock.port);
        entries.insert("dev".to_string(), entry);
        drop(entries);
        let ready = servers.ensure_running("dev").unwrap();
        assert_eq!(ready.session_id, "sess-1");
    }

    #[test]
    fn ensure_running_treats_invalid_session_source_as_stale() {
        let adb = adb_booted("dev");
        adb.on_shell(Some("dev"), "dumpsys package", ShellReply::text(""));
        adb.on_shell(Some("dev"), "pm install", ShellReply::text("Success"));
        let mock = MockUia2::bare();
        mock.route(
            "/status",
            200,
            r#"{"value":{"ready":true,"build":{"version":"10.6.6"}}}"#,
        );
        mock.route("/session", 200, r#"{"sessionId":"sess-1","value":{}}"#);
        // /source → 404 invalid session → source_works returns false fast.
        mock.route(
            "/source",
            404,
            r#"{"value":{"error":"invalid session id"}}"#,
        );
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        insert_running(servers, "dev", mock.port, "sess-1");
        let ready = servers.ensure_running("dev").unwrap();
        assert_eq!(ready.session_id, "sess-1");
        assert!(adb.saw_request("pm install"));
    }

    #[test]
    fn ensure_running_fails_when_server_never_becomes_ready() {
        let adb = adb_booted("dev");
        adb.on_shell(Some("dev"), "dumpsys package", ShellReply::text(""));
        adb.on_shell(Some("dev"), "pm install", ShellReply::text("Success"));
        // Bind-then-release a port: forwards/probes get connection refused.
        let dead = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        servers
            .entries
            .lock()
            .insert("dev".to_string(), Entry::new(true));
        // Force the chosen port: pre-seed entry.port so ensure_running uses it.
        servers.entries.lock().get_mut("dev").unwrap().port = Some(dead);
        let err = servers.ensure_running("dev").err().unwrap();
        assert!(err.contains("server not ready"), "err: {err}");
        // Instrumentation was attempted and APKs were installed first.
        assert!(adb.saw_request("pm install"));
    }

    #[test]
    fn wait_for_boot_times_out_when_never_ready() {
        // Raw fake (no adb_booted helper): only the "0" boot reply is
        // registered so the first-match rule actually applies.
        let adb =
            crate::testutil::FakeAdb::start_with(vec![crate::testutil::FakeDevice::ready("dev")]);
        adb.on_shell(
            Some("dev"),
            "getprop sys.boot_completed",
            ShellReply::text("0\n"),
        );
        let err = wait_for_boot(&AdbManager::new().unwrap(), "dev", &|| true).unwrap_err();
        assert!(err.contains("did not finish booting"), "err: {err}");
    }

    #[test]
    fn wait_ready_times_out_on_dead_port() {
        let dead = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let err = wait_ready(dead, &|| true).unwrap_err();
        assert!(err.contains("server not ready"), "err: {err}");
    }

    #[test]
    fn wait_ready_aborts_when_device_leaves() {
        // A live mock proves the abort wins over a would-be successful
        // status poll — `still_present` is checked before every request.
        let mock = MockUia2::bare();
        mock.route(
            "/status",
            200,
            r#"{"value":{"ready":true,"build":{"version":"10.6.6"}}}"#,
        );
        let err = wait_ready(mock.port, &|| false).unwrap_err();
        assert!(err.contains("no longer connected"), "err: {err}");
        assert_eq!(mock.hits("/status"), 0);
    }

    #[test]
    fn start_instrumentation_thread_survives_manager_and_shell_failures() {
        let adb = adb_booted("dev");
        let mgr = AdbManager::new().unwrap();
        // AdbManager::new fails inside the detached thread → warn + return.
        // The manager for the argument must be built BEFORE arming the hook
        // or this call would consume it.
        crate::adb::adb_new_fail_next();
        assert!(start_instrumentation(&mgr, "dev").is_ok());
        // Give the detached thread a moment to consume the hook.
        std::thread::sleep(Duration::from_millis(200));
        crate::adb::adb_new_hook_clear();

        // Instrumentation output containing a failure marker → failed arm.
        adb.on_shell(
            Some("dev"),
            "am instrument",
            ShellReply::text("INSTRUMENTATION_FAILED: no tests"),
        );
        assert!(start_instrumentation(&AdbManager::new().unwrap(), "dev").is_ok());
        std::thread::sleep(Duration::from_millis(200));

        // Clean exit output → success arm of the log line.
        adb.on_shell(
            Some("dev"),
            "am instrument",
            ShellReply::text("INSTRUMENTATION_STATUS: ok"),
        );
        assert!(start_instrumentation(&AdbManager::new().unwrap(), "dev").is_ok());
        std::thread::sleep(Duration::from_millis(200));
    }

    // ---------- stop / disable / reconcile failure arms ----------

    #[test]
    fn stop_device_server_logs_force_stop_failure() {
        let adb = adb_booted("dev");
        adb.on_shell(
            Some("dev"),
            "am force-stop",
            ShellReply::fail("device offline"),
        );
        // port = None → forward_remove is skipped entirely.
        stop_device_server(&AdbManager::new().unwrap(), "dev", None);
        // With a port, killforward still runs (best effort).
        stop_device_server(&AdbManager::new().unwrap(), "dev", Some(45999));
    }

    #[test]
    fn stop_all_returns_early_when_adb_is_unavailable() {
        let _adb = adb_booted("dev"); // holds fake_adb_lock + addr override
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        insert_running(servers, "dev", 46000, "s");
        crate::adb::adb_new_fail_next();
        servers.stop_all(); // AdbManager::new fails → early return
        crate::adb::adb_new_hook_clear();
        // Entry is untouched — still tracked.
        assert!(servers.status("dev").is_some());
    }

    #[test]
    fn disable_thread_tolerates_adb_failure() {
        let _adb = adb_booted("dev");
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        insert_running(servers, "dev", 46001, "s");
        crate::adb::adb_new_fail_next();
        servers.set_enabled(false);
        // Detached thread's AdbManager::new fails → no teardown, entry stays
        // Disabled from the main-thread state flip.
        std::thread::sleep(Duration::from_millis(300));
        crate::adb::adb_new_hook_clear();
        assert_eq!(
            servers.status("dev").unwrap().state,
            UiAutomatorState::Disabled
        );
    }

    #[test]
    fn reconcile_cleanup_thread_tolerates_adb_failure() {
        let _adb = adb_booted("dev");
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        insert_running(servers, "dev", 46002, "s");
        crate::adb::adb_new_fail_next();
        // "dev" vanished → cleanup thread spawned; its AdbManager::new fails.
        servers.reconcile(&[]);
        std::thread::sleep(Duration::from_millis(300));
        crate::adb::adb_new_hook_clear();
        assert!(servers.status("dev").is_none());
    }

    #[test]
    fn restart_worker_tolerates_adb_failure_during_teardown() {
        let adb = adb_booted("dev");
        let mock = MockUia2::start();
        adb.map_device_endpoint("tcp:6790", mock.addr());
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        // Running entry pointing at the mock; restart keeps entry.port.
        insert_running(servers, "dev", mock.port, "old-session");
        crate::adb::adb_new_fail_next();
        servers.restart("dev").unwrap();
        // restart_worker's first AdbManager::new fails → teardown skipped;
        // ensure_running then reuses the still-running mock server. Keep the
        // one-shot hook armed until the asynchronous worker has consumed it.
        assert!(wait_until(Duration::from_secs(15), || {
            servers
                .status("dev")
                .is_some_and(|s| s.state == UiAutomatorState::Running)
        }));
        crate::adb::adb_new_hook_clear();
        assert_eq!(
            servers.status("dev").unwrap().version.as_deref(),
            Some("10.6.6")
        );
    }

    // ---------- session_call / running_session edge arms ----------

    #[test]
    fn session_call_returns_none_when_disabled() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(false)));
        insert_running(servers, "dev", 46010, "s");
        assert_eq!(servers.page_source(Some("dev")), None);
        assert!(servers.tap(Some("dev"), 1, 1).is_none());
        assert!(servers.swipe(Some("dev"), 0, 0, 1, 1, 10).is_none());
        assert!(servers.screenshot(Some("dev")).is_none());
    }

    #[test]
    fn running_session_covers_none_arms() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        // Unknown serial.
        assert_eq!(servers.page_source(Some("ghost")), None);

        // Entry exists but is not Running.
        servers
            .entries
            .lock()
            .insert("dev".to_string(), Entry::new(true));
        assert_eq!(servers.page_source(Some("dev")), None);

        // Running but missing port.
        {
            let mut entries = servers.entries.lock();
            let entry = entries.get_mut("dev").unwrap();
            entry.status.state = UiAutomatorState::Running;
            entry.port = None;
            entry.session_id = Some("s".to_string());
        }
        assert_eq!(servers.page_source(Some("dev")), None);

        // Running with port but no session id.
        {
            let mut entries = servers.entries.lock();
            let entry = entries.get_mut("dev").unwrap();
            entry.port = Some(46011);
            entry.session_id = None;
        }
        assert_eq!(servers.page_source(Some("dev")), None);

        // Two tracked devices + serial None → ambiguous → None.
        insert_running(servers, "dev2", 46012, "s2");
        // Fix dev's session so both are Running.
        servers.entries.lock().get_mut("dev").unwrap().session_id = Some("s1".to_string());
        assert_eq!(servers.page_source(None), None);
        // Single-device lookup still works.
        assert!(servers.page_source(Some("dev")).is_none()); // port 46011 dead → Other → None
        let status = servers.status("dev").unwrap();
        assert_eq!(status.state, UiAutomatorState::Error);
    }

    #[test]
    fn mark_failed_on_unknown_serial_is_a_noop() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        servers.mark_failed("ghost", "nope".to_string());
        assert!(servers.status("ghost").is_none());
    }

    #[test]
    fn session_call_second_failure_after_fresh_session_is_other() {
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        let mock = MockUia2::bare();
        // Request order: /source → 404 invalid → /session → fresh id →
        // retried /source → 500 → SourceError::Other → mark_failed(e).
        mock.script(&[
            (404, r#"{"value":{"error":"invalid session id"}}"#),
            (200, r#"{"sessionId":"fresh","value":{}}"#),
            (500, r#"{"value":{"message":"wedged"}}"#),
        ]);
        insert_running(servers, "dev", mock.port, "old");
        assert_eq!(servers.page_source(Some("dev")), None);
        let status = servers.status("dev").unwrap();
        assert_eq!(status.state, UiAutomatorState::Error);
        assert!(status.message.unwrap().contains("wedged"));
    }

    // ---------- finish_worker disabled-notify arm ----------

    #[test]
    fn finish_worker_while_disabled_notifies_on_status_change() {
        let adb = adb_booted("dev");
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        insert_running(servers, "dev", 46020, "s");
        servers.set_enabled(false);
        // Force a non-Disabled status while disabled so finish_worker sees a
        // real transition → notify + (for Ok) teardown attempt.
        {
            let mut entries = servers.entries.lock();
            entries.get_mut("dev").unwrap().status =
                UiAutomatorStatus::new(UiAutomatorState::Error);
        }
        servers.finish_worker(
            "dev",
            Ok(Ready {
                port: 46020,
                session_id: "s".to_string(),
                version: "v".to_string(),
            }),
        );
        assert_eq!(
            servers.status("dev").unwrap().state,
            UiAutomatorState::Disabled
        );
        assert!(wait_until(Duration::from_secs(5), || {
            adb.saw_request("am force-stop")
        }));
    }

    #[test]
    fn finish_worker_while_disabled_tolerates_adb_failure() {
        let _adb = adb_booted("dev");
        let servers: &'static UiAutomatorServers =
            Box::leak(Box::new(UiAutomatorServers::new(true)));
        insert_running(servers, "dev", 46021, "s");
        servers.set_enabled(false);
        {
            let mut entries = servers.entries.lock();
            entries.get_mut("dev").unwrap().status =
                UiAutomatorStatus::new(UiAutomatorState::Error);
        }
        crate::adb::adb_new_fail_next();
        servers.finish_worker(
            "dev",
            Ok(Ready {
                port: 46021,
                session_id: "s".to_string(),
                version: "v".to_string(),
            }),
        );
        crate::adb::adb_new_hook_clear();
        assert_eq!(
            servers.status("dev").unwrap().state,
            UiAutomatorState::Disabled
        );
    }

    #[test]
    fn parse_version_name_ignores_empty_values() {
        assert_eq!(parse_version_name("versionName=\n"), None);
        assert_eq!(parse_version_name("versionName=  \n"), None);
        assert_eq!(parse_version_name("versionName=1.2.3"), Some("1.2.3"));
    }
}
