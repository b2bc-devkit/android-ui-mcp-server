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
const STATUS_TIMEOUT: Duration = Duration::from_secs(2);
const SOURCE_TIMEOUT: Duration = Duration::from_secs(30);
const BASE_BACKOFF: Duration = Duration::from_secs(5);
const MAX_BACKOFF: Duration = Duration::from_secs(300);

/// Lifecycle state of a device's UiAutomator2 server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UiAutomatorState {
    Stopped,
    Installing,
    Starting,
    Running,
    Error,
    Disabled,
}

/// Status published to the UI for one device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiAutomatorStatus {
    pub state: UiAutomatorState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_port: Option<u16>,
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

struct Entry {
    status: UiAutomatorStatus,
    port: Option<u16>,
    session_id: Option<String>,
    busy: bool,
    failures: u32,
    next_attempt: Instant,
    last_check: Instant,
}

impl Entry {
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
        }
    }
}

struct Ready {
    port: u16,
    session_id: String,
    version: String,
}

/// Registry of per-device UiAutomator2 servers.
pub struct UiAutomatorServers {
    entries: Mutex<HashMap<String, Entry>>,
    changed: tokio::sync::Notify,
    enabled: bool,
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
    pub fn new(enabled: bool) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            changed: tokio::sync::Notify::new(),
            enabled,
        }
    }

    /// Fires whenever any device status changes.
    pub const fn changed(&self) -> &tokio::sync::Notify {
        &self.changed
    }

    /// Current status for `serial`, if the device is tracked.
    pub fn status(&self, serial: &str) -> Option<UiAutomatorStatus> {
        self.entries.lock().get(serial).map(|e| e.status.clone())
    }

    /// Sync tracked devices with the online (`device` state) serials: drop
    /// vanished devices, and start/health-check servers that are due.
    pub fn reconcile(&'static self, online: &[String]) {
        let now = Instant::now();
        let mut due = Vec::new();
        let mut changed = false;
        {
            let mut entries = self.entries.lock();
            let before = entries.len();
            entries.retain(|serial, _| online.contains(serial));
            changed |= entries.len() != before;
            for serial in online {
                let entry = entries.entry(serial.clone()).or_insert_with(|| {
                    changed = true;
                    Entry::new(self.enabled)
                });
                if !self.enabled || entry.busy {
                    continue;
                }
                let is_due = if entry.status.state == UiAutomatorState::Running {
                    now.duration_since(entry.last_check) >= HEALTH_INTERVAL
                } else {
                    now >= entry.next_attempt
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
        let now = Instant::now();
        let mut entries = self.entries.lock();
        let Some(entry) = entries.get_mut(serial) else {
            return;
        };
        entry.busy = false;
        entry.last_check = now;
        let previous = entry.status.clone();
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
        let (port, session_id) = self
            .entries
            .lock()
            .get(serial)
            .map(|e| (e.port, e.session_id.clone()))
            .unwrap_or_default();
        let adb = AdbManager::new()?;
        let port = match port {
            Some(p) => p,
            None => free_local_port()?,
        };
        forward(&adb, serial, port)?;

        // Already running (e.g. left over from a previous app run): reuse it.
        if let Ok(version) = server_status(port) {
            let session_id = match session_id {
                Some(id) => id,
                None => create_session(port)?,
            };
            return Ok(Ready {
                port,
                session_id,
                version,
            });
        }

        install_if_needed(&adb, serial, || {
            self.set_state(serial, UiAutomatorState::Installing, Some(port));
        })?;
        self.set_state(serial, UiAutomatorState::Starting, Some(port));
        start_instrumentation(&adb, serial)?;
        let version = wait_ready(port)?;
        let session_id = create_session(port)?;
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
        if !self.enabled {
            return None;
        }
        let (serial, port, session_id) = {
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
            let picked = (serial, entry.port?, entry.session_id.clone()?);
            drop(entries);
            picked
        };

        match fetch_source(port, &session_id) {
            Ok(xml) => return Some(xml),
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
        match fetch_source(port, &fresh) {
            Ok(xml) => Some(xml),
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

fn parse_source_response(status: u16, mut body: Value) -> Result<String, SourceError> {
    if status == 200 {
        return match body.get_mut("value").map(Value::take) {
            Some(Value::String(xml)) => Ok(xml),
            _ => Err(SourceError::Other("source: missing XML value".to_string())),
        };
    }
    let error = body
        .pointer("/value/error")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if status == 404 && (error == "invalid session id" || error.is_empty()) {
        return Err(SourceError::InvalidSession);
    }
    Err(SourceError::Other(format!(
        "source failed (HTTP {status}): {}",
        error_message(&body)
    )))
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

fn ensure_apk(asset: &str) -> Result<PathBuf, String> {
    let path = apk_cache_path(asset);
    crate::runtime_assets::download_cached(&path, &apk_url(asset))?;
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
    let server_apk = ensure_apk(SERVER_ASSET)?;
    let test_apk = ensure_apk(TEST_ASSET)?;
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
    // Without `-w`, `am` returns immediately and the instrumentation keeps
    // running in the server process after the shell exits.
    let r = adb.shell(
        Some(serial),
        &format!("am instrument -e disableAnalytics true {INSTRUMENTATION} 2>&1"),
    );
    let out = r.output.unwrap_or_default();
    if !r.success || out.contains("INSTRUMENTATION_FAILED") || out.contains("Error:") {
        let detail = r.error.unwrap_or(out);
        return Err(format!("am instrument failed: {}", detail.trim()));
    }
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
