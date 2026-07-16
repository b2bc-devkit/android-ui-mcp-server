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
    pub package_name: String,
    pub socket_name: String,
    pub pid: u32,
}

/// Active WebView session — owns the Playwright controller and connection metadata.
pub struct WebViewSession {
    pub controller: PlaywrightController,
    pub connected_package: String,
    pub connected_socket: String,
    pub local_port: u16,
    pub serial: String,
}

static SESSION: OnceLock<tokio::sync::Mutex<Option<WebViewSession>>> = OnceLock::new();

/// Get the global session lock (initialized lazily on first access).
fn session_lock() -> &'static tokio::sync::Mutex<Option<WebViewSession>> {
    SESSION.get_or_init(|| tokio::sync::Mutex::new(None))
}

/// Regex matching `@?([a-zA-Z0-9_.]+)_devtools_remote(?:_(\d+))?` — same as the TS impl.
fn devtools_remote_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"@?([a-zA-Z0-9_.]+)_devtools_remote(?:_(\d+))?").unwrap())
}

impl WebViewSession {
    /// List all debuggable WebViews on the device.
    ///
    /// Runs `adb shell cat /proc/net/unix | grep webview` (with a `grep devtools`
    /// fallback for newer Android) and parses the socket names. Resolves the
    /// real package name from `/proc/<pid>/cmdline` when the socket name has no
    /// dots (e.g. "webview_devtools_remote").
    pub fn list_webviews(serial: Option<&str>) -> Result<Vec<WebViewInfo>, String> {
        let manager = AdbManager::new()?;
        let result = manager.shell(serial, "cat /proc/net/unix | grep webview");
        let mut output = result.output.unwrap_or_default();
        if !result.success || output.trim().is_empty() {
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
                    let cmd = manager.shell(
                        serial,
                        &format!("cat /proc/{pid}/cmdline 2>/dev/null | tr '\\0' ' '"),
                    );
                    if cmd.success {
                        if let Some(out) = &cmd.output {
                            let resolved = out
                                .split_whitespace()
                                .next()
                                .unwrap_or("")
                                .to_string();
                            if resolved.contains('.') {
                                package_name = resolved;
                            }
                        }
                    }
                }

                let socket_name = caps
                    .get(0)
                    .map(|m| m.as_str().trim_start_matches('@').to_string())
                    .unwrap_or_default();

                // Deduplicate by socket name (same WebView can appear twice).
                if !socket_name.is_empty() && seen.insert(socket_name.clone()) {
                    webviews.push(WebViewInfo {
                        package_name,
                        socket_name,
                        pid,
                    });
                }
            }
        }

        Ok(webviews)
    }

    /// Connect to a WebView. If `package_name` is `None`, connects to the first
    /// available WebView. Replaces any existing connection.
    pub async fn connect(serial: Option<&str>, package_name: Option<&str>) -> Result<String, String> {
        let webviews = Self::list_webviews(serial)?;

        if webviews.is_empty() {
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
                    format!(
                        "No WebView found for package: {pkg}. Available: {}",
                        available.join(", ")
                    )
                })?,
            None => webviews[0].clone(),
        };

        // Find a free local port by binding to port 0, reading the port, then dropping.
        let free_port = {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .map_err(|e| format!("Failed to find free port: {e}"))?;
            listener.local_addr().map_err(|e| e.to_string())?.port()
        };
        // Listener is dropped here, freeing the port.

        // Set up ADB port forwarding: tcp:{port} -> localabstract:{socket}
        let manager = AdbManager::new()?;
        let forward = manager.forward_port(
            serial,
            &format!("tcp:{free_port}"),
            &format!("localabstract:{}", target.socket_name),
        );
        if !forward.success {
            return Err(format!(
                "ADB port-forward failed: {}",
                forward.error.unwrap_or_else(|| "Unknown adb error".to_string())
            ));
        }

        // Fetch the list of debuggable pages from the CDP HTTP endpoint.
        let json_url = format!("http://127.0.0.1:{free_port}/json");
        let pages = match http_get_json(&json_url).await {
            Ok(p) => p,
            Err(e) => {
                let _ = manager.shell(serial, &format!("forward --remove tcp:{free_port}"));
                return Err(format!("Failed to query DevTools endpoint at {json_url}: {e}"));
            }
        };

        let pages_arr = pages
            .as_array()
            .ok_or_else(|| "DevTools /json returned non-array response".to_string())?;
        if pages_arr.is_empty() {
            let _ = manager.shell(serial, &format!("forward --remove tcp:{free_port}"));
            return Err(format!(
                "No debuggable pages found for package '{}'. The WebView may not be visible yet or debugging may be disabled.",
                target.package_name
            ));
        }

        let ws_url = pages_arr[0]
            .get("webSocketDebuggerUrl")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "No webSocketDebuggerUrl in DevTools response".to_string())?;

        // Connect to the CDP WebSocket.
        let cdp = CdpClient::connect(ws_url)
            .await
            .map_err(|e| {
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
            cleanup_session(&old);
        }
        *guard = Some(session);
        drop(guard);

        Ok(target.package_name)
    }

    /// Disconnect from the current WebView and clean up port forwarding.
    pub async fn disconnect() -> Result<(), String> {
        let mut guard = session_lock().lock().await;
        if let Some(session) = guard.take() {
            cleanup_session(&session);
        }
        drop(guard);
        Ok(())
    }

    /// Lock the global session, returning a guard. Returns an error if no
    /// WebView is connected.
    pub async fn lock(
    ) -> Result<tokio::sync::MutexGuard<'static, Option<Self>>, String> {
        let guard = session_lock().lock().await;
        if guard.is_none() {
            return Err(
                "Not connected to any WebView. Use ui_webview connect first."
                    .to_string(),
            );
        }
        Ok(guard)
    }

    /// Check whether a WebView session is currently connected.
    pub async fn is_connected() -> bool {
        session_lock().lock().await.is_some()
    }

    /// Get info about the currently connected session (package name, socket, port).
    pub async fn connection_info() -> Option<(String, String, u16)> {
        session_lock()
            .lock()
            .await
            .as_ref()
            .map(|s| (s.connected_package.clone(), s.connected_socket.clone(), s.local_port))
    }
}

/// Clean up a session: close the CDP connection and remove the ADB port forward.
fn cleanup_session(session: &WebViewSession) {
    session.controller.close();
    if let Ok(manager) = AdbManager::new() {
        let _ = manager.shell(
            Some(&session.serial),
            &format!("forward --remove tcp:{}", session.local_port),
        );
    }
}

/// Minimal HTTP GET client for localhost DevTools endpoints.
///
/// Avoids pulling in `reqwest` — the DevTools `/json` endpoint returns a
/// simple JSON array with Content-Length, no chunked encoding.
async fn http_get_json(url: &str) -> Result<Value, String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    // Parse http://127.0.0.1:PORT/path
    let (port, path) = parse_local_url(url)?;
    // Reject CRLF in the path to prevent HTTP request smuggling.
    if path.contains('\r') || path.contains('\n') {
        return Err(format!("Invalid path characters in URL: {url}"));
    }
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .map_err(|e| format!("TCP connect error: {e}"))?;

    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(request.as_bytes())
        .await
        .map_err(|e| format!("HTTP write error: {e}"))?;

    let mut buf = Vec::new();
    stream
        .read_to_end(&mut buf)
        .await
        .map_err(|e| format!("HTTP read error: {e}"))?;

    let response = String::from_utf8_lossy(&buf);

    // Split headers and body at the first blank line.
    let body_start = response
        .find("\r\n\r\n")
        .ok_or_else(|| "HTTP response has no body separator".to_string())?;
    let headers = &response[..body_start];
    let body = &response[body_start + 4..];

    // Validate the HTTP status code before attempting to parse the body.
    let status_line = headers
        .split("\r\n")
        .next()
        .ok_or_else(|| "Empty HTTP response".to_string())?;
    if !status_line.contains(" 200 ") && !status_line.contains(" 200\r") {
        return Err(format!("HTTP request failed: {status_line}"));
    }

    // Check for chunked encoding — DevTools typically uses Content-Length, but
    // handle chunked as a fallback.
    if headers.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        let dechunked = dechunk(body)?;
        return serde_json::from_str(&dechunked)
            .map_err(|e| format!("JSON parse error: {e}"));
    }

    // If Content-Length is present, trust it; otherwise parse the whole body.
    let body = extract_content_length(headers).map_or(body, |cl| &body[..cl.min(body.len())]);

    serde_json::from_str(body).map_err(|e| format!("JSON parse error: {e}"))
}

/// Parse a `http://127.0.0.1:PORT/path` URL into (port, path).
fn parse_local_url(url: &str) -> Result<(u16, String), String> {
    let url = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .ok_or_else(|| format!("Invalid URL (expected http://): {url}"))?;
    let (host_port, path) = url.split_once('/').unwrap_or((url, ""));
    let (_host, port_str) = host_port
        .split_once(':')
        .ok_or_else(|| format!("URL missing port: {url}"))?;
    let port: u16 = port_str
        .parse()
        .map_err(|_| format!("Invalid port: {port_str}"))?;
    Ok((port, format!("/{path}")))
}

/// Extract the Content-Length value from HTTP response headers.
fn extract_content_length(headers: &str) -> Option<usize> {
    for line in headers.lines() {
        if let Some((key, val)) = line.split_once(':') {
            if key.trim().eq_ignore_ascii_case("content-length") {
                return val.trim().parse().ok();
            }
        }
    }
    None
}

/// Decode an HTTP chunked-transfer body into a single string.
fn dechunk(body: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut pos = 0;
    let bytes = body.as_bytes();
    while pos < bytes.len() {
        // Read chunk size line (hex)
        let nl = body[pos..]
            .find("\r\n")
            .ok_or_else(|| "Chunked body: missing CRLF after size".to_string())?;
        let size_line = &body[pos..pos + nl];
        // Strip chunk extensions (e.g. "1000;name=value") per RFC 7230 §4.1.1.
        let size_str = size_line.split(';').next().unwrap_or(size_line).trim();
        let size: usize = usize::from_str_radix(size_str, 16)
            .map_err(|_| format!("Chunked body: invalid chunk size '{size_str}'"))?;
        pos += nl + 2;
        if size == 0 {
            break;
        }
        if pos + size > bytes.len() {
            return Err("Chunked body: chunk size exceeds remaining data".to_string());
        }
        out.push_str(&body[pos..pos + size]);
        pos += size; // skip chunk data
        // Verify and skip trailing CRLF
        if pos + 2 > bytes.len() || &bytes[pos..pos + 2] != b"\r\n" {
            return Err("Chunked body: missing CRLF after chunk data".to_string());
        }
        pos += 2;
    }
    Ok(out)
}
