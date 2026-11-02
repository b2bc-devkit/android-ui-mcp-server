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
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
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
const BOOT_READY_TIMEOUT: Duration = Duration::from_secs(120);
const BOOT_READY_POLL: Duration = Duration::from_secs(1);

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
        let spawned = std::thread::Builder::new()
            .name(format!("uia2-restart-{serial}"))
            .spawn(move || self.restart_worker(&worker_serial));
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
        let spawned = std::thread::Builder::new()
            .name(name)
            .spawn(move || self.run_worker(&worker_serial));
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
            wait_for_boot(&adb, serial)?;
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

        install_if_needed(&adb, serial, || {
            self.set_state(serial, UiAutomatorState::Installing, Some(port));
        })?;
        self.set_state(serial, UiAutomatorState::Starting, Some(port));
        log::debug!("[UIA2] {serial}: starting instrumentation");
        start_instrumentation(&adb, serial)?;
        let version = wait_ready(port)?;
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
/// `adb_client` is synchronous I/O.
fn wait_for_boot(adb: &AdbManager, serial: &str) -> Result<(), String> {
    let deadline = Instant::now() + BOOT_READY_TIMEOUT;
    loop {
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

fn free_local_port() -> Result<u16, String> {
    std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .map_err(|e| format!("no free local port: {e}"))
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
        Err(r.error.unwrap_or_else(|| "adb forward failed".to_string()))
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
    let mut last = String::new();
    for attempt in 0..ATTEMPTS {
        match create_session(port) {
            Ok(id) => return Ok(id),
            Err(e) => {
                last = e;
                if attempt + 1 < ATTEMPTS {
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
        }
    }
    Err(last)
}

/// Quick `/source` sanity check used to verify a *reused* server still has a
/// working `UiAutomation`. A transient "window busy" error is retried twice.
fn source_works(port: u16, session_id: &str) -> bool {
    for attempt in 0..3 {
        match fetch_source(port, session_id) {
            Ok(_) => return true,
            Err(SourceError::Other(_)) if attempt < 2 => {
                std::thread::sleep(Duration::from_secs(1));
            }
            Err(SourceError::InvalidSession | SourceError::Other(_)) => return false,
        }
    }
    false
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
        log::debug!(
            "[UIA2] {serial}: force-stop failed ({})",
            r.error.unwrap_or_else(|| "unknown".to_string())
        );
    }
    if let Some(port) = port {
        let r = adb.forward_remove(Some(serial), &format!("tcp:{port}"));
        if !r.success {
            log::debug!(
                "[UIA2] {serial}: forward_remove tcp:{port} failed ({})",
                r.error.unwrap_or_else(|| "unknown".to_string())
            );
        }
    }
}

fn apk_cache_path(asset: &str) -> PathBuf {
    crate::runtime_assets::data_dir().join(format!(
        "uiautomator2-server-v{UIA2_SERVER_VERSION}-{asset}"
    ))
}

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

fn ensure_apk(asset: &str, sha256: &str) -> Result<PathBuf, String> {
    let path = apk_cache_path(asset);
    crate::runtime_assets::download_cached(&path, &apk_url(asset), Some(sha256))?;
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

fn install_if_needed(
    adb: &AdbManager,
    serial: &str,
    on_install: impl FnOnce(),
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
    if !server_ok || !test_ok {
        install_apk(adb, serial, &test_apk, "uia2-server-test.apk")?;
    }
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
        return Err(push.error.unwrap_or_else(|| "push failed".to_string()));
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
    let spawned = std::thread::Builder::new()
        .name(format!("uia2-am-{serial}"))
        .spawn(move || {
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
            let failed =
                !r.success || out.contains("INSTRUMENTATION_FAILED") || out.contains("Error:");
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

fn wait_ready(port: u16) -> Result<String, String> {
    let deadline = Instant::now() + STARTUP_TIMEOUT;
    loop {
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

    /// One-shot mock HTTP server returning `body` with HTTP `status`.
    fn mock_server(status: u16, body: &'static str) -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let reply = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(reply.as_bytes());
            }
        });
        port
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
}
