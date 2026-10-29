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
    /// Package name resolved from /proc/<pid>/cmdline or the socket name.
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

/// Regex matching `@?([a-zA-Z0-9_.]+)_devtools_remote(?:_(\d+))?` — same as the TS impl.
fn devtools_remote_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    log::trace!("[webview_session::devtools_remote_re] entered");
    RE.get_or_init(|| {
        Regex::new(r"@?([a-zA-Z0-9_.]+)_devtools_remote(?:_(\d+))?")
            .expect("devtools_remote regex is a valid literal")
    })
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
        let manager = AdbManager::new().map_err(|e| {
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
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .map_err(|e| {
                    log::error!("[webview_session::connect] failed to find free port: {e}");
                    format!("Failed to find free port: {e}")
                })?;
            listener
                .local_addr()
                .map_err(|e| {
                    log::error!("[webview_session::connect] failed to get local addr: {e}");
                    e.to_string()
                })?
                .port()
        };
        log::debug!("[webview_session::connect] allocated free port: {free_port}");
        // Listener is dropped here, freeing the port.

        // Set up ADB port forwarding: tcp:{port} -> localabstract:{socket}
        let manager = AdbManager::new().map_err(|e| {
            log::error!("[webview_session::connect] AdbManager::new() failed: {e}");
            e
        })?;
        let forward = manager.forward_port(
            serial,
            &format!("tcp:{free_port}"),
            &format!("localabstract:{}", target.socket_name),
        );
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

        // Fetch the list of debuggable pages from the CDP HTTP endpoint.
        let json_url = format!("http://127.0.0.1:{free_port}/json");
        let pages = match http_get_json(&json_url).await {
            Ok(p) => p,
            Err(e) => {
                log::error!(
                    "[webview_session::connect] failed to query DevTools endpoint at {json_url}: {e}"
                );
                let _ = manager.shell(serial, &format!("forward --remove tcp:{free_port}"));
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
            let _ = manager.shell(serial, &format!("forward --remove tcp:{free_port}"));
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
            let _ = manager.shell(serial, &format!("forward --remove tcp:{free_port}"));
            format!("WebSocket connect error: {e}")
        })?;

        // Enable the Runtime domain so we receive console events.
        let _ = cdp.send("Runtime.enable", serde_json::json!({})).await;

        let controller = PlaywrightController::new(cdp);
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

/// Clean up a session: close the CDP connection and remove the ADB port forward.
fn cleanup_session(session: &WebViewSession) {
    log::trace!(
        "[webview_session::cleanup_session] entered for package={:?}",
        session.connected_package
    );
    session.controller.close();
    if let Ok(manager) = AdbManager::new() {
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
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    log::trace!("[webview_session::http_get_json] entered with url={url:?}");

    // Parse http://127.0.0.1:PORT/path
    let (port, path) = parse_local_url(url)?;
    // Reject CRLF in the path to prevent HTTP request smuggling.
    if path.contains('\r') || path.contains('\n') {
        log::error!("[webview_session::http_get_json] invalid path characters in URL: {url:?}");
        return Err(format!("Invalid path characters in URL: {url}"));
    }
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .map_err(|e| {
            log::error!(
                "[webview_session::http_get_json] TCP connect error to 127.0.0.1:{port}: {e}"
            );
            format!("TCP connect error: {e}")
        })?;
    log::debug!("[webview_session::http_get_json] connected to 127.0.0.1:{port}");

    let request =
        format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.map_err(|e| {
        log::error!("[webview_session::http_get_json] HTTP write error: {e}");
        format!("HTTP write error: {e}")
    })?;

    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.map_err(|e| {
        log::error!("[webview_session::http_get_json] HTTP read error: {e}");
        format!("HTTP read error: {e}")
    })?;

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
    let status_line = headers.split("\r\n").next().ok_or_else(|| {
        log::error!("[webview_session::http_get_json] empty HTTP response");
        "Empty HTTP response".to_string()
    })?;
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
