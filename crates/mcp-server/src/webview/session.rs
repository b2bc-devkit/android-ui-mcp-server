//! WebView session manager — singleton CDP connection lifecycle.
//!
//! Mirrors `src/webview/chromeDevTools.ts` + `src/playwright/controller.ts`:
//! discovers debuggable WebViews via `adb shell cat /proc/net/unix | grep webview`,
//! sets up ADB port forwarding, connects to the CDP WebSocket, and exposes
//! a global `PlaywrightController` that the 28 `pw_*` tools share.

use crate::adb::AdbManager;
use crate::playwright::PlaywrightController;
use crate::webview::CdpClient;
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

/// A debuggable WebView discovered on the device.
#[derive(Clone, Debug)]
pub struct WebViewInfo {
    /// Package name resolved from `/proc/<pid>/cmdline` or the socket name.
    pub package_name: String,
    /// DevTools abstract socket name (without the leading @).
    pub socket_name: String,
    /// PID of the process hosting the WebView, 0 when unknown.
    pub pid: u32,
}

/// Active WebView session — owns the Playwright controller and connection metadata.
#[derive(Debug)]
pub struct WebViewSession {
    /// Playwright controller bound to this session's CDP connection.
    pub controller: PlaywrightController,
    /// Package name of the connected WebView.
    pub connected_package: String,
    /// DevTools socket name of the connected WebView.
    pub connected_socket: String,
    /// Local TCP port forwarded to the DevTools socket.
    pub local_port: u16,
    /// ADB serial of the device hosting the session.
    pub serial: String,
}

static SESSION: OnceLock<tokio::sync::Mutex<Option<WebViewSession>>> = OnceLock::new();

/// Get the global session lock (initialized lazily on first access).
fn session_lock() -> &'static tokio::sync::Mutex<Option<WebViewSession>> {
    log::trace!("[webview_session::session_lock] entered");
    SESSION.get_or_init(|| tokio::sync::Mutex::new(None))
}

/// `AdbManager::new` is infallible in production builds. Under `cfg(test)`
/// the Nth call (1-based) since the last `ADB_MANAGER_CALLS` reset fails —
/// see the `ADB_MANAGER_FAIL_AT` hook. Every caller of this function runs
/// under the session test lock in tests, so the sequence is deterministic.
fn adb_manager() -> Result<AdbManager, String> {
    #[cfg(test)]
    {
        let call = ADB_MANAGER_CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        if call == ADB_MANAGER_FAIL_AT.load(std::sync::atomic::Ordering::SeqCst) {
            return Err("forced AdbManager::new failure for test".to_string());
        }
    }
    AdbManager::new()
}

/// Test hook: 1-based call number of [`adb_manager`] that should fail;
/// `usize::MAX` disables the hook. Reset [`ADB_MANAGER_CALLS`] to 0 before
/// each scenario so call numbering is deterministic.
#[cfg(test)]
static ADB_MANAGER_FAIL_AT: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(usize::MAX);

/// Test hook: counts [`adb_manager`] invocations (see [`ADB_MANAGER_FAIL_AT`]).
#[cfg(test)]
static ADB_MANAGER_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Test-only helper: reset the [`adb_manager`] failure hook and counter.
#[cfg(test)]
fn reset_adb_manager_hook() {
    ADB_MANAGER_CALLS.store(0, std::sync::atomic::Ordering::SeqCst);
    ADB_MANAGER_FAIL_AT.store(usize::MAX, std::sync::atomic::Ordering::SeqCst);
}

/// Binding `127.0.0.1:0` is effectively infallible in production builds;
/// under `cfg(test)` the next call fails once when `FORCE_BIND_FAILURE`
/// is set.
async fn bind_ephemeral() -> std::io::Result<tokio::net::TcpListener> {
    #[cfg(test)]
    if FORCE_BIND_FAILURE.swap(false, std::sync::atomic::Ordering::SeqCst) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AddrInUse,
            "forced bind failure for test",
        ));
    }
    tokio::net::TcpListener::bind("127.0.0.1:0").await
}

/// Test hook: makes the next [`bind_ephemeral`] call fail once.
#[cfg(test)]
static FORCE_BIND_FAILURE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// `local_addr` on a bound listener is infallible in production builds;
/// under `cfg(test)` the next call fails once when
/// `FORCE_LOCAL_ADDR_FAILURE` is set.
fn listener_port(listener: &tokio::net::TcpListener) -> std::io::Result<u16> {
    #[cfg(test)]
    if FORCE_LOCAL_ADDR_FAILURE.swap(false, std::sync::atomic::Ordering::SeqCst) {
        return Err(std::io::Error::other("forced local_addr failure for test"));
    }
    listener.local_addr().map(|a| a.port())
}

/// Test hook: makes the next [`listener_port`] call fail once.
#[cfg(test)]
static FORCE_LOCAL_ADDR_FAILURE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Test hook: makes the next [`WebViewSession::connect`] report an ADB
/// port-forward failure without issuing `host:forward`.
#[cfg(test)]
static FORCE_FORWARD_FAILURE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Test hook: makes the next [`WebViewSession::disconnect`] call return an
/// error once. `disconnect` is infallible in production, so without this
/// seam the `Err` arm in the `ui_webview disconnect` command is unreachable.
#[cfg(test)]
pub(crate) static FORCE_DISCONNECT_FAILURE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Test hook: extra delay (ms) between TCP connect and the HTTP write in
/// [`http_get_json`], so server-side resets can land before the client
/// writes — staging the "HTTP write error" path deterministically.
#[cfg(test)]
static HTTP_WRITE_DELAY_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Regex matching `@?([a-zA-Z0-9_.]+)_devtools_remote(?:_(\d+))?` — same as the TS impl.
fn devtools_remote_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    log::trace!("[webview_session::devtools_remote_re] entered");
    RE.get_or_init(|| {
        Regex::new(r"@?([a-zA-Z0-9_.]+)_devtools_remote(?:_(\d+))?")
            .expect("devtools_remote regex is a valid literal")
    })
}

/// RAII guard that removes the ADB port forward on drop unless disarmed.
/// Covers every exit path out of [`WebViewSession::connect`] — including
/// future cancellation of the calling task, which explicit error-branch
/// cleanups cannot intercept. When the connect succeeds the guard is
/// disarmed and the resulting session owns the forward (removed by
/// [`cleanup_session`]).
struct ForwardGuard {
    // Owns the very manager that created the forward — reusing it on drop
    // avoids a fresh `AdbManager::new` per cleanup, which in tests would
    // consume the deterministic `ADB_MANAGER_FAIL_AT` call sequence.
    manager: AdbManager,
    serial: Option<String>,
    port: u16,
    armed: bool,
}

impl ForwardGuard {
    fn new(manager: AdbManager, serial: Option<&str>, port: u16) -> Self {
        Self {
            manager,
            serial: serial.map(str::to_string),
            port,
            armed: true,
        }
    }

    /// Stop managing the forward — ownership transferred to the session.
    const fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for ForwardGuard {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let _ = self.manager.shell(
            self.serial.as_deref(),
            &format!("forward --remove tcp:{}", self.port),
        );
        log::debug!(
            "[webview_session] forward guard removed tcp:{} (connect did not complete)",
            self.port
        );
    }
}

/// Issue the ADB `forward tcp:{port} localabstract:{socket}` for a new
/// session. Under `cfg(test)` the next call reports failure once when
/// `FORCE_FORWARD_FAILURE` is set.
fn adb_forward(
    manager: &AdbManager,
    serial: Option<&str>,
    free_port: u16,
    socket_name: &str,
) -> crate::adb::AdbResult {
    #[cfg(test)]
    if FORCE_FORWARD_FAILURE.swap(false, std::sync::atomic::Ordering::SeqCst) {
        return crate::adb::AdbResult {
            success: false,
            output: None,
            error: None,
        };
    }
    manager.forward_port(
        serial,
        &format!("tcp:{free_port}"),
        &format!("localabstract:{socket_name}"),
    )
}

impl WebViewSession {
    /// List all debuggable WebViews on the device.
    ///
    /// Runs `adb shell cat /proc/net/unix | grep webview` (with a `grep devtools`
    /// fallback for newer Android) and parses the socket names. Resolves the
    /// real package name from `/proc/<pid>/cmdline` when the socket name has no
    /// dots (e.g. "webview_devtools_remote").
    ///
    /// # Errors
    ///
    /// Returns `Err` if the ADB manager cannot be initialised.
    pub fn list_webviews(serial: Option<&str>) -> Result<Vec<WebViewInfo>, String> {
        log::trace!("[webview_session::list_webviews] entered with serial={serial:?}");
        let manager = adb_manager().map_err(|e| {
            log::error!("[webview_session::list_webviews] AdbManager::new() failed: {e}");
            e
        })?;
        let result = manager.shell(serial, "cat /proc/net/unix | grep webview");
        let mut output = result.output.unwrap_or_default();
        if !result.success || output.trim().is_empty() {
            log::debug!(
                "[webview_session::list_webviews] no webview sockets found, trying 'grep devtools' fallback"
            );
            let alt = manager.shell(serial, "cat /proc/net/unix | grep devtools");
            if alt.success {
                output = alt.output.unwrap_or_default();
            }
        }

        let re = devtools_remote_re();
        let mut webviews: Vec<WebViewInfo> = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for line in output.lines() {
            if let Some(caps) = re.captures(line) {
                let mut package_name = caps
                    .get(1)
                    .map(|m| m.as_str().to_string())
                    .unwrap_or_default();
                let pid: u32 = caps
                    .get(2)
                    .and_then(|m| m.as_str().parse().ok())
                    .unwrap_or(0);

                // When PID is present and the name has no dots, resolve the real
                // package name from /proc/<pid>/cmdline.
                if pid > 0 && !package_name.contains('.') {
                    log::trace!(
                        "[webview_session::list_webviews] resolving package name from /proc/{pid}/cmdline"
                    );
                    let cmd = manager.shell(
                        serial,
                        &format!("cat /proc/{pid}/cmdline 2>/dev/null | tr '\\0' ' '"),
                    );
                    if cmd.success
                        && let Some(out) = &cmd.output
                    {
                        let resolved = out.split_whitespace().next().unwrap_or("").to_string();
                        if resolved.contains('.') {
                            log::debug!(
                                "[webview_session::list_webviews] resolved package: {resolved:?} (pid={pid})"
                            );
                            package_name = resolved;
                        }
                    }
                }

                let socket_name = caps
                    .get(0)
                    .map(|m| m.as_str().trim_start_matches('@').to_string())
                    .unwrap_or_default();

                // Deduplicate by socket name (same WebView can appear twice).
                if !socket_name.is_empty() && seen.insert(socket_name.clone()) {
                    log::debug!(
                        "[webview_session::list_webviews] found WebView: package={package_name:?}, socket={socket_name:?}, pid={pid}"
                    );
                    webviews.push(WebViewInfo {
                        package_name,
                        socket_name,
                        pid,
                    });
                }
            }
        }

        log::debug!(
            "[webview_session::list_webviews] returning {} WebView(s)",
            webviews.len()
        );
        Ok(webviews)
    }

    /// Connect to a WebView. If `package_name` is `None`, connects to the first
    /// available WebView. Replaces any existing connection.
    ///
    /// # Errors
    ///
    /// Returns `Err` if WebView discovery fails, no debuggable WebView
    /// matches, a free port cannot be bound, ADB port forwarding fails, the
    /// DevTools endpoint is unreachable, or the CDP handshake fails.
    pub async fn connect(
        serial: Option<&str>,
        package_name: Option<&str>,
    ) -> Result<String, String> {
        log::trace!(
            "[webview_session::connect] entered with serial={serial:?}, package_name={package_name:?}"
        );
        let webviews = Self::list_webviews(serial).map_err(|e| {
            log::error!("[webview_session::connect] list_webviews failed: {e}");
            e
        })?;

        if webviews.is_empty() {
            log::error!("[webview_session::connect] no debuggable WebView found");
            return Err(
                "No debuggable WebView found. Open a screen with WebView content and ensure webContentsDebuggingEnabled=true."
                    .to_string(),
            );
        }

        let target = match package_name {
            Some(pkg) => webviews
                .iter()
                .find(|wv| wv.package_name.contains(pkg) || wv.socket_name.contains(pkg))
                .cloned()
                .ok_or_else(|| {
                    let available: Vec<String> =
                        webviews.iter().map(|w| w.package_name.clone()).collect();
                    log::error!("[webview_session::connect] no WebView found for package: {pkg}. Available: {}", available.join(", "));
                    format!(
                        "No WebView found for package: {pkg}. Available: {}",
                        available.join(", ")
                    )
                })?,
            None => webviews[0].clone(),
        };
        log::debug!(
            "[webview_session::connect] target: package={:?}, socket={:?}",
            target.package_name,
            target.socket_name
        );

        // Find a free local port by binding to port 0, reading the port, then dropping.
        let free_port = {
            let listener = bind_ephemeral().await.map_err(|e| {
                log::error!("[webview_session::connect] failed to find free port: {e}");
                format!("Failed to find free port: {e}")
            })?;
            listener_port(&listener).map_err(|e| {
                log::error!("[webview_session::connect] failed to get local addr: {e}");
                e.to_string()
            })?
        };
        log::debug!("[webview_session::connect] allocated free port: {free_port}");
        // Listener is dropped here, freeing the port.

        // Set up ADB port forwarding: tcp:{port} -> localabstract:{socket}
        let manager = adb_manager().map_err(|e| {
            log::error!("[webview_session::connect] AdbManager::new() failed: {e}");
            e
        })?;
        let forward = adb_forward(&manager, serial, free_port, &target.socket_name);
        if !forward.success {
            let err = format!(
                "ADB port-forward failed: {}",
                forward
                    .error
                    .unwrap_or_else(|| "Unknown adb error".to_string())
            );
            log::error!("[webview_session::connect] {err}");
            return Err(err);
        }
        log::debug!(
            "[webview_session::connect] ADB port forward established: tcp:{free_port} → localabstract:{}",
            target.socket_name
        );
        // From here on the forward exists — the guard removes it on any
        // error return, panics, or cancellation of this task.
        let mut forward_guard = ForwardGuard::new(manager, serial, free_port);

        // Fetch the list of debuggable pages from the CDP HTTP endpoint.
        let json_url = format!("http://127.0.0.1:{free_port}/json");
        let pages = match http_get_json(&json_url).await {
            Ok(p) => p,
            Err(e) => {
                log::error!(
                    "[webview_session::connect] failed to query DevTools endpoint at {json_url}: {e}"
                );
                return Err(format!(
                    "Failed to query DevTools endpoint at {json_url}: {e}"
                ));
            }
        };

        let pages_arr = pages.as_array().ok_or_else(|| {
            log::error!("[webview_session::connect] DevTools /json returned non-array response");
            "DevTools /json returned non-array response".to_string()
        })?;
        if pages_arr.is_empty() {
            log::error!(
                "[webview_session::connect] no debuggable pages for package '{}'",
                target.package_name
            );
            return Err(format!(
                "No debuggable pages found for package '{}'. The WebView may not be visible yet or debugging may be disabled.",
                target.package_name
            ));
        }

        let ws_url = pages_arr[0]
            .get("webSocketDebuggerUrl")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                log::error!(
                    "[webview_session::connect] no webSocketDebuggerUrl in DevTools response"
                );
                "No webSocketDebuggerUrl in DevTools response".to_string()
            })?;
        log::debug!("[webview_session::connect] WebSocket URL: {ws_url}");

        // Connect to the CDP WebSocket.
        let cdp = CdpClient::connect(ws_url).await.map_err(|e| {
            log::error!("[webview_session::connect] WebSocket connect error: {e}");
            format!("WebSocket connect error: {e}")
        })?;

        // Enable the Runtime domain so we receive console events. This
        // doubles as the session liveness probe: a suspended or destroyed
        // renderer (background WebView) never answers, and installing such
        // a dead session would make every later command time out — failing
        // the connect here surfaces the problem immediately instead.
        cdp.send("Runtime.enable", serde_json::json!({}))
            .await
            .map_err(|e| {
                log::error!("[webview_session::connect] renderer unresponsive: {e}");
                format!(
                    "WebView renderer is unresponsive: {e}. \
                     Bring the WebView to the foreground and retry."
                )
            })?;

        let controller = PlaywrightController::new(cdp);

        // Install the automation payload eagerly. Console capture is a
        // page-side monkey-patch that only sees entries logged after it is
        // installed — deferring installation to the first payload-backed
        // command would silently drop everything logged in between,
        // including anything a bare evaluate produces. Best-effort: the
        // unconditional re-injection in ensure_payload self-heals contexts
        // lost to navigation, so a failed install here must not break the
        // connection itself.
        if let Err(e) = controller.ensure_payload().await {
            log::warn!(
                "[webview_session::connect] eager payload injection failed (will retry on first use): {e}"
            );
        }

        let serial_str = serial.unwrap_or("default").to_string();

        let session = Self {
            controller,
            connected_package: target.package_name.clone(),
            connected_socket: target.socket_name.clone(),
            local_port: free_port,
            serial: serial_str,
        };

        // Replace any existing session — clean up the old port forward first.
        let mut guard = session_lock().lock().await;
        if let Some(old) = guard.take() {
            log::debug!("[webview_session::connect] cleaning up previous session");
            cleanup_session(&old);
        }
        *guard = Some(session);
        drop(guard);

        // The session now owns the port forward — disarm the guard so the
        // forward survives; `cleanup_session` removes it on disconnect.
        forward_guard.disarm();

        log::info!(
            "[webview_session::connect] connected to WebView: {}",
            target.package_name
        );
        Ok(target.package_name)
    }

    /// Disconnect from the current WebView and clean up port forwarding.
    ///
    /// # Errors
    ///
    /// Currently never fails � the Result is kept for API symmetry with
    /// the other session operations.
    pub async fn disconnect() -> Result<(), String> {
        log::trace!("[webview_session::disconnect] entered");
        #[cfg(test)]
        if FORCE_DISCONNECT_FAILURE.swap(false, std::sync::atomic::Ordering::SeqCst) {
            return Err("forced disconnect failure for test".to_string());
        }
        let mut guard = session_lock().lock().await;
        if let Some(session) = guard.take() {
            log::info!(
                "[webview_session::disconnect] disconnecting from {}",
                session.connected_package
            );
            cleanup_session(&session);
        } else {
            log::debug!("[webview_session::disconnect] no active session to disconnect");
        }
        drop(guard);
        Ok(())
    }

    /// Lock the global session, returning a guard. Returns an error if no
    /// WebView is connected.
    ///
    /// # Errors
    ///
    /// Returns `Err` when no WebView session is connected.
    pub async fn lock() -> Result<tokio::sync::MutexGuard<'static, Option<Self>>, String> {
        log::trace!("[webview_session::lock] entered");
        let guard = session_lock().lock().await;
        if guard.is_none() {
            log::error!("[webview_session::lock] not connected to any WebView");
            return Err("Not connected to any WebView. Use ui_webview connect first.".to_string());
        }
        Ok(guard)
    }

    /// Check whether a WebView session is currently connected.
    pub async fn is_connected() -> bool {
        log::trace!("[webview_session::is_connected] entered");
        session_lock().lock().await.is_some()
    }

    /// Get info about the currently connected session (package name, socket, port).
    pub async fn connection_info() -> Option<(String, String, u16)> {
        log::trace!("[webview_session::connection_info] entered");
        session_lock().lock().await.as_ref().map(|s| {
            (
                s.connected_package.clone(),
                s.connected_socket.clone(),
                s.local_port,
            )
        })
    }
}

/// Test-only: install `session` as the global session, cleaning up any
/// previously installed one (mirrors the replace-on-connect behaviour).
#[cfg(test)]
pub(crate) async fn install_session_for_test(session: WebViewSession) {
    let mut guard = session_lock().lock().await;
    if let Some(old) = guard.replace(session) {
        cleanup_session(&old);
    }
}

/// Test-only: remove the global session (if any) and clean it up.
#[cfg(test)]
pub(crate) async fn clear_session_for_test() {
    let mut guard = session_lock().lock().await;
    if let Some(session) = guard.take() {
        cleanup_session(&session);
    }
}

/// Clean up a session: close the CDP connection and remove the ADB port forward.
fn cleanup_session(session: &WebViewSession) {
    log::trace!(
        "[webview_session::cleanup_session] entered for package={:?}",
        session.connected_package
    );
    session.controller.close();
    if let Ok(manager) = adb_manager() {
        let _ = manager.shell(
            Some(&session.serial),
            &format!("forward --remove tcp:{}", session.local_port),
        );
        log::debug!(
            "[webview_session::cleanup_session] removed port forward tcp:{} for {}",
            session.local_port,
            session.connected_package
        );
    } else {
        log::warn!("[webview_session::cleanup_session] failed to create AdbManager for cleanup");
    }
}

/// Minimal HTTP GET client for localhost DevTools endpoints.
///
/// Avoids pulling in `reqwest` — the DevTools `/json` endpoint returns a
/// simple JSON array with Content-Length, no chunked encoding.
async fn http_get_json(url: &str) -> Result<Value, String> {
    use tokio::io::AsyncWriteExt;
    log::trace!("[webview_session::http_get_json] entered with url={url:?}");

    // Parse http://127.0.0.1:PORT/path
    let (port, path) = parse_local_url(url)?;
    // Reject CRLF in the path to prevent HTTP request smuggling.
    if path.contains('\r') || path.contains('\n') {
        log::error!("[webview_session::http_get_json] invalid path characters in URL: {url:?}");
        return Err(format!("Invalid path characters in URL: {url}"));
    }
    let mut stream = tokio::time::timeout(
        HTTP_CONNECT_TIMEOUT,
        tokio::net::TcpStream::connect(("127.0.0.1", port)),
    )
    .await
    .map_err(|_| {
        log::error!("[webview_session::http_get_json] TCP connect to 127.0.0.1:{port} timed out");
        format!("TCP connect to 127.0.0.1:{port} timed out")
    })?
    .map_err(|e| {
        log::error!("[webview_session::http_get_json] TCP connect error to 127.0.0.1:{port}: {e}");
        format!("TCP connect error: {e}")
    })?;
    log::debug!("[webview_session::http_get_json] connected to 127.0.0.1:{port}");

    #[cfg(test)]
    {
        crate::webview::testkit::enable_trace_logs();
        let delay_ms = HTTP_WRITE_DELAY_MS.load(std::sync::atomic::Ordering::SeqCst);
        if delay_ms > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
        }
    }

    let request =
        format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.map_err(|e| {
        log::error!("[webview_session::http_get_json] HTTP write error: {e}");
        format!("HTTP write error: {e}")
    })?;

    // Read the response incrementally and stop as soon as it is complete
    // per its framing (Content-Length or the chunked terminator). The
    // WebView DevTools HTTP server honours neither `Connection: close` nor
    // any other EOF signal — it keeps the socket open indefinitely — so
    // `read_to_end` would block forever even though the full response has
    // already arrived. EOF is still accepted as a completion signal for
    // simple servers that do close.
    let buf = read_http_response(&mut stream).await?;

    let response = String::from_utf8_lossy(&buf);
    log::trace!(
        "[webview_session::http_get_json] received {} bytes",
        response.len()
    );

    // Split headers and body at the first blank line.
    let body_start = response.find("\r\n\r\n").ok_or_else(|| {
        log::error!("[webview_session::http_get_json] HTTP response has no body separator");
        "HTTP response has no body separator".to_string()
    })?;
    let headers = &response[..body_start];
    let body = &response[body_start + 4..];

    // Validate the HTTP status code before attempting to parse the body.
    // `split` always yields at least one item, even for an empty header block.
    let status_line = headers.split("\r\n").next().unwrap_or_default();
    if !status_line.contains(" 200 ") && !status_line.contains(" 200\r") {
        log::error!("[webview_session::http_get_json] HTTP request failed: {status_line}");
        return Err(format!("HTTP request failed: {status_line}"));
    }

    // Check for chunked encoding — DevTools typically uses Content-Length, but
    // handle chunked as a fallback.
    if headers
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        log::debug!("[webview_session::http_get_json] response uses chunked encoding");
        let dechunked = dechunk(body)?;
        return serde_json::from_str(&dechunked).map_err(|e| {
            log::error!("[webview_session::http_get_json] JSON parse error: {e}");
            format!("JSON parse error: {e}")
        });
    }

    // If Content-Length is present, trust it; otherwise parse the whole body.
    let body = extract_content_length(headers).map_or(body, |cl| &body[..cl.min(body.len())]);

    serde_json::from_str(body).map_err(|e| {
        log::error!("[webview_session::http_get_json] JSON parse error: {e}");
        format!("JSON parse error: {e}")
    })
}

/// Timeout for the TCP connect to the local DevTools endpoint. Loopback
/// connects are near-instant when the listener exists; this only guards
/// against a half-open forward socket.
const HTTP_CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Timeout for a single read while receiving the HTTP response. Any forward
/// progress resets the clock, so slow-but-alive servers are not cut off —
/// only a stalled transfer times out. Shortened under `cfg(test)` so the
/// timeout path is exercisable — same pattern as the CDP `SEND_TIMEOUT_MS`.
#[cfg(test)]
const HTTP_READ_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(1_000);
#[cfg(not(test))]
const HTTP_READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Hard cap on the HTTP response size. The DevTools `/json` payload is a few
/// hundred bytes; anything beyond a few MiB is a misbehaving endpoint.
const HTTP_MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

/// Read one HTTP response from `stream`, stopping as soon as the framing
/// marks it complete (Content-Length bytes received, or the chunked
/// terminator) — EOF also completes the response for simple servers.
///
/// # Errors
///
/// Returns `Err` when a read fails, stalls past [`HTTP_READ_TIMEOUT`], or the
/// response exceeds [`HTTP_MAX_RESPONSE_BYTES`].
async fn read_http_response(stream: &mut tokio::net::TcpStream) -> Result<Vec<u8>, String> {
    use tokio::io::AsyncReadExt;
    let mut buf = Vec::with_capacity(8192);
    let mut chunk = [0u8; 8192];
    loop {
        if http_response_complete(&buf) {
            log::debug!(
                "[webview_session::read_http_response] response complete after {} bytes (no EOF needed)",
                buf.len()
            );
            return Ok(buf);
        }
        let n = match tokio::time::timeout(HTTP_READ_TIMEOUT, stream.read(&mut chunk)).await {
            Ok(Ok(n)) => n,
            Ok(Err(e)) => {
                log::error!("[webview_session::read_http_response] HTTP read error: {e}");
                return Err(format!("HTTP read error: {e}"));
            }
            Err(_) => {
                log::error!(
                    "[webview_session::read_http_response] HTTP response timed out after {} bytes",
                    buf.len()
                );
                return Err(format!(
                    "HTTP response timed out after {HTTP_READ_TIMEOUT:?} without progress"
                ));
            }
        };
        if n == 0 {
            log::debug!(
                "[webview_session::read_http_response] EOF after {} bytes",
                buf.len()
            );
            return Ok(buf);
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() > HTTP_MAX_RESPONSE_BYTES {
            log::error!("[webview_session::read_http_response] response exceeds size cap");
            return Err("HTTP response exceeds size limit".to_string());
        }
    }
}

/// Whether `buf` already holds a complete HTTP response per its framing:
/// - `Content-Length` present → all body bytes received,
/// - `Transfer-Encoding: chunked` → the terminating chunk received,
/// - otherwise (or headers incomplete) → false, keep reading until EOF.
fn http_response_complete(buf: &[u8]) -> bool {
    let Some(header_end) = find_header_end(buf) else {
        return false;
    };
    let headers = String::from_utf8_lossy(&buf[..header_end]);
    let body = &buf[header_end + 4..];
    if headers
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        chunked_body_complete(body)
    } else if let Some(cl) = extract_content_length(&headers) {
        body.len() >= cl
    } else {
        false
    }
}

/// Byte offset of the `\r\n\r\n` header terminator in `buf`.
fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

/// Whether `body` holds a complete chunked-transfer body, i.e. chunk framing
/// can be walked up to and including the zero-size terminating chunk and its
/// trailing CRLF. Trailers (never emitted by the DevTools endpoint) are not
/// supported — their presence simply keeps this returning false until EOF.
fn chunked_body_complete(body: &[u8]) -> bool {
    let mut pos = 0;
    loop {
        // Need a full chunk-size line first.
        let Some(nl) = body[pos..].windows(2).position(|w| w == b"\r\n") else {
            return false;
        };
        let size_line = &body[pos..pos + nl];
        let size_str = std::str::from_utf8(size_line).unwrap_or("");
        let size_str = size_str.split(';').next().unwrap_or(size_str).trim();
        let Ok(size) = usize::from_str_radix(size_str, 16) else {
            return false;
        };
        pos += nl + 2;
        if size == 0 {
            // Terminating chunk: the final CRLF must follow.
            return body.len() >= pos + 2 && &body[pos..pos + 2] == b"\r\n";
        }
        // Need the chunk data plus its trailing CRLF.
        if body.len() < pos + size + 2 {
            return false;
        }
        pos += size + 2;
    }
}

/// Parse a `http://127.0.0.1:PORT/path` URL into (port, path).
fn parse_local_url(url: &str) -> Result<(u16, String), String> {
    log::trace!("[webview_session::parse_local_url] entered with url={url:?}");
    let url = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .ok_or_else(|| {
            log::error!(
                "[webview_session::parse_local_url] invalid URL (expected http://): {url:?}"
            );
            format!("Invalid URL (expected http://): {url}")
        })?;
    let (host_port, path) = url.split_once('/').unwrap_or((url, ""));
    let (_host, port_str) = host_port.split_once(':').ok_or_else(|| {
        log::error!("[webview_session::parse_local_url] URL missing port: {url:?}");
        format!("URL missing port: {url}")
    })?;
    let port: u16 = port_str.parse().map_err(|_| {
        log::error!("[webview_session::parse_local_url] invalid port: {port_str:?}");
        format!("Invalid port: {port_str}")
    })?;
    Ok((port, format!("/{path}")))
}

/// Extract the Content-Length value from HTTP response headers.
fn extract_content_length(headers: &str) -> Option<usize> {
    log::trace!("[webview_session::extract_content_length] entered");
    for line in headers.lines() {
        if let Some((key, val)) = line.split_once(':')
            && key.trim().eq_ignore_ascii_case("content-length")
        {
            return val.trim().parse().ok();
        }
    }
    None
}

/// Decode an HTTP chunked-transfer body into a single string.
fn dechunk(body: &str) -> Result<String, String> {
    log::trace!(
        "[webview_session::dechunk] entered, body length: {}",
        body.len()
    );
    let mut out = String::new();
    let mut pos = 0;
    let bytes = body.as_bytes();
    while pos < bytes.len() {
        // Read chunk size line (hex)
        let nl = body[pos..].find("\r\n").ok_or_else(|| {
            log::error!("[webview_session::dechunk] missing CRLF after chunk size");
            "Chunked body: missing CRLF after size".to_string()
        })?;
        let size_line = &body[pos..pos + nl];
        // Strip chunk extensions (e.g. "1000;name=value") per RFC 7230 §4.1.1.
        let size_str = size_line.split(';').next().unwrap_or(size_line).trim();
        let size: usize = usize::from_str_radix(size_str, 16).map_err(|_| {
            log::error!("[webview_session::dechunk] invalid chunk size: '{size_str}'");
            format!("Chunked body: invalid chunk size '{size_str}'")
        })?;
        pos += nl + 2;
        if size == 0 {
            break;
        }
        if pos + size > bytes.len() {
            log::error!("[webview_session::dechunk] chunk size exceeds remaining data");
            return Err("Chunked body: chunk size exceeds remaining data".to_string());
        }
        out.push_str(&body[pos..pos + size]);
        pos += size; // skip chunk data
        // Verify and skip trailing CRLF
        if pos + 2 > bytes.len() || &bytes[pos..pos + 2] != b"\r\n" {
            log::error!("[webview_session::dechunk] missing CRLF after chunk data");
            return Err("Chunked body: missing CRLF after chunk data".to_string());
        }
        pos += 2;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::significant_drop_tightening,
        clippy::fn_params_excessive_bools,
        reason = "RAII test guards are held for the whole test; helper bools select test scenarios"
    )]
    use super::*;
    use crate::testutil::{FakeAdb, FakeDevice, ShellReply};
    use crate::webview::testkit::{FakeCdp, TestSession, enable_trace_logs, session_test_guard};
    use serde_json::json;
    use std::sync::atomic::Ordering;

    /// A `/proc/net/unix` line advertising `socket` (with a trailing newline).
    fn unix_line(socket: &str) -> String {
        format!("0000000000000000: 00000002 00000000 00010000 0001 01 12345 @{socket}\n")
    }

    /// FakeAdb preloaded with one ready device and a webview socket line for
    /// `com.example.app_devtools_remote`.
    fn adb_with_webview() -> FakeAdb {
        let adb = FakeAdb::start_with(vec![FakeDevice::ready("emulator-5554")]);
        adb.on_shell(
            None,
            "grep webview",
            ShellReply::text(unix_line("com.example.app_devtools_remote")),
        );
        adb
    }

    /// `connect` grabs an ephemeral local port (bind → drop → ADB forward
    /// rebind); under parallel test load another listener can claim the port
    /// in the gap, and a global `AdbManager::new` hook armed by a concurrent
    /// test can be consumed here — both surface as transport-shaped errors
    /// instead of the deterministic outcome under test. Retries past those;
    /// any other result (success or a deterministic error) returns at once.
    async fn connect_retry_transient(serial: Option<&str>) -> Result<String, String> {
        const TRANSIENT: &[&str] = &[
            "Failed to query DevTools endpoint",
            "ADB port-forward failed",
            "test-injected AdbManager::new",
        ];
        let mut last = Err(String::from("connect_retry_transient: no attempt run"));
        for _ in 0..8 {
            match WebViewSession::connect(serial, None).await {
                Err(e) if TRANSIENT.iter().any(|t| e.contains(t)) => last = Err(e),
                result => return result,
            }
            tokio::task::yield_now().await;
        }
        last
    }

    /// Build a minimal [`WebViewSession`] for install/clear tests. The backing
    /// FakeCdp is dropped immediately -- no CDP calls are made on these
    /// sessions, only lifecycle cleanup.
    async fn make_session(package: &str) -> WebViewSession {
        let cdp = FakeCdp::start().await;
        let client = CdpClient::connect(&cdp.ws_url())
            .await
            .expect("cdp connect");
        WebViewSession {
            controller: PlaywrightController::new(client),
            connected_package: package.to_string(),
            connected_socket: format!("{package}_devtools_remote"),
            local_port: 0,
            serial: "test-serial".to_string(),
        }
    }

    /// Spawn a one-shot HTTP server that answers the first connection with
    /// `response` (a complete HTTP/1.1 response). Returns the bound port.
    fn spawn_http_server(response: &'static str) -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind http server");
        let port = listener.local_addr().expect("local_addr").port();
        std::thread::spawn(move || {
            drop(listener.accept().map(|(mut s, _)| {
                let mut buf = [0u8; 8192];
                let _ = std::io::Read::read(&mut s, &mut buf);
                let _ = std::io::Write::write_all(&mut s, response.as_bytes());
            }));
        });
        port
    }

    /// Spawn a server that RSTs the connection via `SO_LINGER { 0 }` --
    /// `socket2` exposes the setsockopt that stable `std` keeps unstable.
    /// `read_first` waits for the client's request bytes before resetting
    /// (deterministic read error after a successful write).
    fn spawn_rst_server(read_first: bool) -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind rst server");
        let port = listener.local_addr().expect("local_addr").port();
        std::thread::spawn(move || {
            // `map` runs the closure only on `Ok` — an accept error needs no
            // branch of its own here; `drop` discards the `Result`.
            drop(listener.accept().map(|(mut s, _)| {
                if read_first {
                    let mut buf = [0u8; 8192];
                    let _ = std::io::Read::read(&mut s, &mut buf);
                }
                let _ = socket2::SockRef::from(&s).set_linger(Some(std::time::Duration::ZERO));
            }));
        });
        port
    }

    // --- list_webviews ---

    #[tokio::test]
    async fn list_webviews_parses_dedups_and_resolves_pid() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let adb = FakeAdb::start_with(vec![FakeDevice::ready("emulator-5554")]);
        adb.on_shell(
            None,
            "grep webview",
            ShellReply::text(format!(
                "{}{}{}noise line\n",
                unix_line("com.example.app_devtools_remote"),
                unix_line("webview_devtools_remote_4321"),
                unix_line("com.example.app_devtools_remote"),
            )),
        );
        adb.on_shell(None, "cmdline", ShellReply::text("com.real.app "));

        let webviews = WebViewSession::list_webviews(Some("emulator-5554")).unwrap();
        assert_eq!(webviews.len(), 2);
        assert_eq!(webviews[0].package_name, "com.example.app");
        assert_eq!(webviews[0].socket_name, "com.example.app_devtools_remote");
        assert_eq!(webviews[0].pid, 0);
        assert_eq!(webviews[1].package_name, "com.real.app");
        assert_eq!(webviews[1].socket_name, "webview_devtools_remote_4321");
        assert_eq!(webviews[1].pid, 4321);
    }

    #[tokio::test]
    async fn list_webviews_falls_back_to_devtools_grep() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let adb = FakeAdb::start_with(vec![FakeDevice::ready("emulator-5554")]);
        adb.on_shell(None, "grep webview", ShellReply::text(""));
        adb.on_shell(
            None,
            "grep devtools",
            ShellReply::text(unix_line("com.fb.app_devtools_remote")),
        );
        let webviews = WebViewSession::list_webviews(None).unwrap();
        assert_eq!(webviews.len(), 1);
        assert_eq!(webviews[0].package_name, "com.fb.app");
    }

    #[tokio::test]
    async fn list_webviews_empty_when_no_sockets() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let _adb = FakeAdb::start_with(vec![FakeDevice::ready("emulator-5554")]);
        let webviews = WebViewSession::list_webviews(None).unwrap();
        assert!(webviews.is_empty());
    }

    #[tokio::test]
    async fn list_webviews_stays_empty_when_both_greps_fail() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let adb = FakeAdb::start_with(vec![FakeDevice::ready("emulator-5554")]);
        adb.on_shell(None, "grep webview", ShellReply::fail("adb broke"));
        adb.on_shell(None, "grep devtools", ShellReply::fail("still broke"));
        let webviews = WebViewSession::list_webviews(None).unwrap();
        assert!(webviews.is_empty());
    }

    #[tokio::test]
    async fn list_webviews_keeps_socket_name_when_cmdline_unresolved() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let adb = FakeAdb::start_with(vec![FakeDevice::ready("emulator-5554")]);
        adb.on_shell(
            None,
            "grep webview",
            ShellReply::text(unix_line("webview_devtools_remote_77")),
        );
        // cmdline reply has no dots -- package stays "webview".
        adb.on_shell(None, "cmdline", ShellReply::text("webview "));
        let webviews = WebViewSession::list_webviews(None).unwrap();
        assert_eq!(webviews.len(), 1);
        assert_eq!(webviews[0].package_name, "webview");
        assert_eq!(webviews[0].pid, 77);
    }

    #[tokio::test]
    async fn list_webviews_tolerates_cmdline_shell_failure() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let adb = FakeAdb::start_with(vec![FakeDevice::ready("emulator-5554")]);
        adb.on_shell(
            None,
            "grep webview",
            ShellReply::text(unix_line("webview_devtools_remote_88")),
        );
        // The /proc/<pid>/cmdline lookup fails at the ADB level -- the
        // socket-derived name is kept.
        adb.on_shell(None, "cmdline", ShellReply::fail("shell broke"));
        let webviews = WebViewSession::list_webviews(None).unwrap();
        assert_eq!(webviews.len(), 1);
        assert_eq!(webviews[0].package_name, "webview");
        assert_eq!(webviews[0].pid, 88);
    }

    #[tokio::test]
    async fn list_webviews_propagates_manager_error() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        ADB_MANAGER_FAIL_AT.store(1, Ordering::SeqCst);
        let err = WebViewSession::list_webviews(None).unwrap_err();
        assert!(err.contains("forced AdbManager"), "unexpected: {err}");
    }

    // --- connect: early failures ---

    #[tokio::test]
    async fn connect_fails_without_webviews() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let _adb = FakeAdb::start_with(vec![FakeDevice::ready("emulator-5554")]);
        let err = WebViewSession::connect(None, None).await.unwrap_err();
        assert!(err.contains("No debuggable WebView"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn connect_fails_for_unknown_package() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let _adb = adb_with_webview();
        let err = WebViewSession::connect(None, Some("nonexistent.pkg"))
            .await
            .unwrap_err();
        assert!(
            err.contains("No WebView found for package: nonexistent.pkg"),
            "unexpected: {err}"
        );
        assert!(err.contains("com.example.app"), "missing list: {err}");
    }

    #[tokio::test]
    async fn connect_fails_when_devtools_unreachable() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let _adb = adb_with_webview();
        // No map_device_endpoint -- the forward proxy cannot reach the target.
        let err = WebViewSession::connect(None, None).await.unwrap_err();
        assert!(err.contains("DevTools endpoint"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn connect_fails_on_non_array_pages() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let adb = adb_with_webview();
        let cdp = FakeCdp::start().await;
        cdp.set_pages(json!({"not": "an array"}));
        adb.map_device_endpoint("localabstract:com.example.app_devtools_remote", cdp.addr());
        let err = connect_retry_transient(None).await.unwrap_err();
        assert!(err.contains("non-array"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn connect_fails_on_empty_pages() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let adb = adb_with_webview();
        let cdp = FakeCdp::start().await;
        cdp.set_pages(json!([]));
        adb.map_device_endpoint("localabstract:com.example.app_devtools_remote", cdp.addr());
        let err = connect_retry_transient(None).await.unwrap_err();
        assert!(err.contains("No debuggable pages"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn connect_fails_on_missing_ws_url() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let adb = adb_with_webview();
        let cdp = FakeCdp::start().await;
        cdp.set_pages(json!([{"title": "no ws url"}]));
        adb.map_device_endpoint("localabstract:com.example.app_devtools_remote", cdp.addr());
        let err = connect_retry_transient(None).await.unwrap_err();
        assert!(err.contains("webSocketDebuggerUrl"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn connect_fails_on_ws_refused() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let adb = adb_with_webview();
        let cdp = FakeCdp::start().await;
        cdp.set_pages(json!([{
            "title": "bad ws",
            "webSocketDebuggerUrl": "ws://127.0.0.1:1/devtools/page/1",
        }]));
        adb.map_device_endpoint("localabstract:com.example.app_devtools_remote", cdp.addr());
        let err = connect_retry_transient(None).await.unwrap_err();
        assert!(err.contains("WebSocket connect error"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn connect_fails_on_bind_error() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let _adb = adb_with_webview();
        FORCE_BIND_FAILURE.store(true, Ordering::SeqCst);
        let err = WebViewSession::connect(None, None).await.unwrap_err();
        assert!(
            err.contains("Failed to find free port"),
            "unexpected: {err}"
        );
    }

    #[tokio::test]
    async fn connect_fails_on_local_addr_error() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let _adb = adb_with_webview();
        FORCE_LOCAL_ADDR_FAILURE.store(true, Ordering::SeqCst);
        let err = WebViewSession::connect(None, None).await.unwrap_err();
        assert!(err.contains("forced local_addr"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn connect_fails_on_forward_error() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let _adb = adb_with_webview();
        FORCE_FORWARD_FAILURE.store(true, Ordering::SeqCst);
        let err = WebViewSession::connect(None, None).await.unwrap_err();
        assert!(err.contains("ADB port-forward failed"), "unexpected: {err}");
        assert!(err.contains("Unknown adb error"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn connect_fails_on_second_manager_error() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let _adb = adb_with_webview();
        // connect() calls adb_manager() twice: inside list_webviews (call 1)
        // and for the forward (call 2). Fail the second.
        ADB_MANAGER_FAIL_AT.store(2, Ordering::SeqCst);
        let err = WebViewSession::connect(None, None).await.unwrap_err();
        assert!(err.contains("forced AdbManager"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn connect_fails_when_list_webviews_manager_fails() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        // Fail the very first adb_manager() call (inside list_webviews) --
        // connect's own map_err closure around list_webviews runs.
        ADB_MANAGER_FAIL_AT.store(1, Ordering::SeqCst);
        let err = WebViewSession::connect(None, None).await.unwrap_err();
        assert!(err.contains("forced AdbManager"), "unexpected: {err}");
    }

    // --- connect: success + lifecycle ---

    #[tokio::test]
    async fn connect_installs_session_and_disconnect_cleans_up() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let adb = adb_with_webview();
        let cdp = FakeCdp::start().await;
        adb.map_device_endpoint("localabstract:com.example.app_devtools_remote", cdp.addr());

        let package = connect_retry_transient(Some("emulator-5554"))
            .await
            .unwrap();
        assert_eq!(package, "com.example.app");
        assert!(WebViewSession::is_connected().await);
        let info = WebViewSession::connection_info().await.unwrap();
        assert_eq!(info.0, "com.example.app");
        assert_eq!(info.1, "com.example.app_devtools_remote");
        assert!(info.2 > 0);
        {
            let guard = WebViewSession::lock().await.unwrap();
            assert!(guard.is_some());
        }

        WebViewSession::disconnect().await.unwrap();
        assert!(!WebViewSession::is_connected().await);
        assert!(WebViewSession::connection_info().await.is_none());
        assert!(adb.saw_request("forward --remove"));
    }

    #[tokio::test]
    async fn connect_replaces_existing_session() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let adb = adb_with_webview();
        let cdp = FakeCdp::start().await;
        adb.map_device_endpoint("localabstract:com.example.app_devtools_remote", cdp.addr());

        connect_retry_transient(None).await.unwrap();
        // Second connect replaces the first -- old session is cleaned up.
        let package = connect_retry_transient(None).await.unwrap();
        assert_eq!(package, "com.example.app");
        assert!(WebViewSession::is_connected().await);
        WebViewSession::disconnect().await.unwrap();
        assert!(!WebViewSession::is_connected().await);
    }

    /// The first attempt fails with a TRANSIENT-classified `AdbManager::new`
    /// error → the `last = Err(e)` arm and `yield_now`; the retry then
    /// connects normally → the `return result` arm.
    #[tokio::test]
    async fn connect_retry_transient_retries_then_succeeds() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let adb = adb_with_webview();
        let cdp = FakeCdp::start().await;
        adb.map_device_endpoint("localabstract:com.example.app_devtools_remote", cdp.addr());
        crate::adb::adb_new_fail_next();
        let package = connect_retry_transient(None).await.unwrap();
        assert_eq!(package, "com.example.app");
        WebViewSession::disconnect().await.unwrap();
    }

    /// Every attempt transient (forward succeeds, no CDP endpoint answers
    /// the DevTools query) → the loop exhausts and returns `last`.
    #[tokio::test]
    async fn connect_retry_transient_exhausts_on_persistent_failure() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        let _adb = adb_with_webview();
        let err = connect_retry_transient(None).await.unwrap_err();
        assert!(
            err.contains("Failed to query DevTools endpoint"),
            "unexpected: {err}"
        );
    }

    #[tokio::test]
    async fn disconnect_without_session_is_ok() {
        let _sg = session_test_guard().await;
        clear_session_for_test().await;
        WebViewSession::disconnect().await.unwrap();
        assert!(WebViewSession::lock().await.is_err());
        assert!(!WebViewSession::is_connected().await);
        assert!(WebViewSession::connection_info().await.is_none());
    }

    #[tokio::test]
    async fn install_session_replaces_and_clear_removes() {
        let _sg = session_test_guard().await;
        reset_adb_manager_hook();
        clear_session_for_test().await;
        install_session_for_test(make_session("com.one.app").await).await;
        assert!(WebViewSession::is_connected().await);
        // Second install replaces the first (cleanup_session on the old one).
        install_session_for_test(make_session("com.two.app").await).await;
        let info = WebViewSession::connection_info().await.unwrap();
        assert_eq!(info.0, "com.two.app");
        clear_session_for_test().await;
        assert!(!WebViewSession::is_connected().await);
    }

    #[tokio::test]
    async fn cleanup_session_survives_manager_error() {
        // TestSession::connect() holds the session-test guard itself.
        let session = TestSession::connect().await;
        // cleanup_session's adb_manager() call is the next one -- fail it so
        // the `else` (warn) branch runs.
        reset_adb_manager_hook();
        ADB_MANAGER_FAIL_AT.store(1, Ordering::SeqCst);
        session.disconnect().await;
        assert!(!WebViewSession::is_connected().await);
    }

    // --- http_get_json + helpers ---

    /// Server that writes the full response but never closes the connection —
    /// the exact behaviour of the WebView DevTools HTTP endpoint, which keeps
    /// the socket open despite `Connection: close`. The reader must complete
    /// from the Content-Length framing alone; with the old `read_to_end`
    /// implementation this test would hang forever.
    fn spawn_never_close_server(response: &'static str) -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind http server");
        let port = listener.local_addr().expect("local_addr").port();
        std::thread::spawn(move || {
            drop(listener.accept().map(|(mut s, _)| {
                let mut buf = [0u8; 8192];
                let _ = std::io::Read::read(&mut s, &mut buf);
                let _ = std::io::Write::write_all(&mut s, response.as_bytes());
                // Keep the socket open — no shutdown, no close. The thread
                // parks itself; the socket dies with the test process.
                std::thread::park();
            }));
        });
        port
    }

    #[tokio::test]
    async fn http_get_json_content_length_and_no_length() {
        let port = spawn_http_server(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 11\r\n\r\n[{\"a\": 1}]",
        );
        let v = http_get_json(&format!("http://127.0.0.1:{port}/json"))
            .await
            .unwrap();
        assert_eq!(v, json!([{"a": 1}]));

        let port2 = spawn_http_server("HTTP/1.1 200 OK\r\nX-Custom: y\r\n\r\n{\"b\": 2}");
        let v2 = http_get_json(&format!("http://127.0.0.1:{port2}/json"))
            .await
            .unwrap();
        assert_eq!(v2, json!({"b": 2}));
    }

    #[tokio::test]
    async fn http_get_json_completes_without_eof_when_content_length_arrives() {
        // Regression test for the production hang: the WebView DevTools
        // endpoint answers /json but never closes the socket, so EOF never
        // comes. The response must complete from its Content-Length framing.
        let body = "[{\"id\": \"x\"}]";
        let response: &'static str = Box::leak(
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                body.len(),
                body
            )
            .into_boxed_str(),
        );
        let port = spawn_never_close_server(response);
        let v = tokio::time::timeout(
            std::time::Duration::from_millis(5_000),
            http_get_json(&format!("http://127.0.0.1:{port}/json")),
        )
        .await
        .expect("http_get_json must not wait for EOF")
        .unwrap();
        assert_eq!(v, json!([{"id": "x"}]));
    }

    #[tokio::test]
    async fn http_get_json_completes_without_eof_when_chunked_terminator_arrives() {
        let port = spawn_never_close_server(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n[]\r\n0\r\n\r\n",
        );
        let v = tokio::time::timeout(
            std::time::Duration::from_millis(5_000),
            http_get_json(&format!("http://127.0.0.1:{port}/json")),
        )
        .await
        .expect("chunked response must not wait for EOF")
        .unwrap();
        assert_eq!(v, json!([]));
    }

    #[tokio::test]
    async fn http_get_json_times_out_when_server_never_responds() {
        // A half-open forward socket accepts the TCP connection but no bytes
        // ever arrive — the read must time out instead of hanging forever.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind silent server");
        let port = listener.local_addr().expect("local_addr").port();
        std::thread::spawn(move || {
            drop(listener.accept().map(|(s, _)| {
                // Read the request but never write anything back.
                let mut buf = [0u8; 8192];
                let mut s = s;
                let _ = std::io::Read::read(&mut s, &mut buf);
                std::thread::park();
            }));
        });
        let err = http_get_json(&format!("http://127.0.0.1:{port}/json"))
            .await
            .unwrap_err();
        assert!(err.contains("timed out"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn http_get_json_chunked_response() {
        let port = spawn_http_server(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n[]\r\n0\r\n\r\n",
        );
        let v = http_get_json(&format!("http://127.0.0.1:{port}/json"))
            .await
            .unwrap();
        assert_eq!(v, json!([]));
    }

    #[tokio::test]
    async fn http_get_json_chunked_invalid_json() {
        // Valid chunk framing but a non-JSON body -> JSON parse error.
        let port = spawn_http_server(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n8\r\nnot-json\r\n0\r\n\r\n",
        );
        let err = http_get_json(&format!("http://127.0.0.1:{port}/json"))
            .await
            .unwrap_err();
        assert!(err.contains("JSON parse error"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn http_get_json_error_paths() {
        // Non-200 status.
        let port = spawn_http_server("HTTP/1.1 500 Broken\r\nContent-Length: 2\r\n\r\n[]");
        let err = http_get_json(&format!("http://127.0.0.1:{port}/json"))
            .await
            .unwrap_err();
        assert!(err.contains("HTTP request failed"), "unexpected: {err}");

        // No header/body separator.
        let port2 = spawn_http_server("HTTP/1.1 200 OK\r\nContent-Length: 2");
        let err2 = http_get_json(&format!("http://127.0.0.1:{port2}/json"))
            .await
            .unwrap_err();
        assert!(err2.contains("no body separator"), "unexpected: {err2}");

        // Invalid JSON body.
        let port3 = spawn_http_server("HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nxyz");
        let err3 = http_get_json(&format!("http://127.0.0.1:{port3}/json"))
            .await
            .unwrap_err();
        assert!(err3.contains("JSON parse error"), "unexpected: {err3}");

        // TCP connect refused.
        let err4 = http_get_json("http://127.0.0.1:1/json").await.unwrap_err();
        assert!(err4.contains("TCP connect error"), "unexpected: {err4}");

        // CRLF in path rejected before connecting.
        let err5 = http_get_json("http://127.0.0.1:80/a\r\nb")
            .await
            .unwrap_err();
        assert!(
            err5.contains("Invalid path characters"),
            "unexpected: {err5}"
        );

        // https:// scheme is also accepted by parse_local_url.
        let port6 = spawn_http_server("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n[]");
        let v6 = http_get_json(&format!("https://127.0.0.1:{port6}/json"))
            .await
            .unwrap();
        assert_eq!(v6, json!([]));
    }

    #[tokio::test]
    async fn http_get_json_read_error_on_rst_after_request() {
        // Server reads the request (proving the client write succeeded),
        // then RSTs -- client's read_to_end fails deterministically.
        let port = spawn_rst_server(true);
        let err = http_get_json(&format!("http://127.0.0.1:{port}/json"))
            .await
            .unwrap_err();
        assert!(err.contains("HTTP read error"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn http_get_json_write_error_on_immediate_rst() {
        // Delay the client's write so the server's linger-0 RST always lands
        // first — the write then fails deterministically.
        HTTP_WRITE_DELAY_MS.store(100, Ordering::SeqCst);
        let mut saw_write_error = false;
        for attempt in 0..10 {
            // attempt 0 reads the request before resetting, yielding a
            // deterministic read error — covers the loop's non-write-error
            // branch. Later attempts RST before the delayed write lands.
            let port = spawn_rst_server(attempt == 0);
            let err = http_get_json(&format!("http://127.0.0.1:{port}/json"))
                .await
                .unwrap_err();
            if err.contains("HTTP write error") {
                saw_write_error = true;
                break;
            }
        }
        HTTP_WRITE_DELAY_MS.store(0, Ordering::SeqCst);
        assert!(saw_write_error, "never observed an HTTP write error");
    }

    // --- parse_local_url / extract_content_length / dechunk ---

    #[test]
    fn parse_local_url_variants() {
        enable_trace_logs();
        assert_eq!(
            parse_local_url("http://127.0.0.1:8080/json").unwrap(),
            (8080, "/json".to_string())
        );
        assert_eq!(
            parse_local_url("http://127.0.0.1:80").unwrap(),
            (80, "/".to_string())
        );
        assert_eq!(
            parse_local_url("https://127.0.0.1:443/x").unwrap(),
            (443, "/x".to_string())
        );
        assert!(parse_local_url("ftp://127.0.0.1:21/x").is_err());
        assert!(parse_local_url("http://127.0.0.1/x").is_err());
        assert!(parse_local_url("http://127.0.0.1:abc/x").is_err());
        assert!(parse_local_url("http://127.0.0.1:99999/x").is_err());
    }

    #[test]
    fn extract_content_length_variants() {
        enable_trace_logs();
        assert_eq!(
            extract_content_length("HTTP/1.1 200 OK\r\nContent-Length: 42\r\nX: y"),
            Some(42)
        );
        assert_eq!(extract_content_length("a\r\ncontent-length: 7"), Some(7));
        assert_eq!(extract_content_length("HTTP/1.1 200 OK\r\nX: y"), None);
        assert_eq!(extract_content_length("Content-Length: abc"), None);
        assert_eq!(
            extract_content_length("Content-Length: 5\r\nContent-Length: 9"),
            Some(5)
        );
    }

    #[test]
    fn dechunk_valid_and_invalid() {
        enable_trace_logs();
        assert_eq!(
            dechunk("5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n").unwrap(),
            "hello world"
        );
        assert_eq!(dechunk("2;ext=1\r\n[]\r\n0\r\n\r\n").unwrap(), "[]");
        assert_eq!(dechunk("").unwrap(), "");
        assert!(dechunk("zz\r\n").is_err());
        assert!(dechunk("5").is_err());
        assert!(dechunk("ff\r\nshort").is_err());
        assert!(dechunk("5\r\nhelloX").is_err());
    }
}
