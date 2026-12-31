//! Chrome DevTools Protocol client — WebSocket + JSON-RPC for WebView automation.
//!
//! Replaces `src/webview/chromeDevTools.ts`. Connects to the WebView's
//! debugging port (discovered via `adb shell cat /proc/net/unix | grep webview_devtools`)
//! and sends CDP commands (Runtime.evaluate, DOM.querySelector, etc.).
//!
//! Uses `tokio-tungstenite` for WebSocket transport instead of the `ws` Node package.

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::{Mutex, mpsc, oneshot};
use tokio_tungstenite::tungstenite::Message;

/// Timeout for the WebSocket handshake with the DevTools endpoint. ADB
/// forward sockets accept TCP connections even when the device side is
/// broken, so an unbounded handshake could stall a connect forever.
const WS_CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Pending CDP response channels keyed by message ID.
type PendingMap =
    Arc<Mutex<std::collections::HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

/// CDP client — manages a WebSocket connection to a Chrome/WebView debugging port.
///
/// Cheap to clone: the client is a handle to the connection actor task, so
/// clones share the same WebSocket and multiplex commands by message id.
#[derive(Debug, Clone)]
pub struct CdpClient {
    sender: mpsc::UnboundedSender<CdpCommand>,
}

enum CdpCommand {
    Send {
        method: String,
        params: Value,
        response: oneshot::Sender<Result<Value, String>>,
    },
    Close,
}

impl CdpClient {
    /// Connect to a CDP debugging endpoint (e.g. ws://127.0.0.1:9222/devtools/page/...).
    /// Validates that the URL points to localhost only to prevent SSRF —
    /// a compromised device could return a malicious external WebSocket URL.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the URL is not localhost or the WebSocket handshake fails.
    pub async fn connect(ws_url: &str) -> Result<Self, String> {
        log::trace!("[cdp_client::connect] entered with ws_url={ws_url:?}");
        if !ws_url.starts_with("ws://127.0.0.1:")
            && !ws_url.starts_with("ws://[::1]:")
            && !ws_url.starts_with("ws://localhost:")
        {
            log::error!("[cdp_client::connect] rejected non-localhost WebSocket URL: {ws_url:?}");
            return Err(format!(
                "CDP WebSocket URL must be localhost-only, got: {ws_url}"
            ));
        }
        let (ws_stream, _) =
            tokio::time::timeout(WS_CONNECT_TIMEOUT, tokio_tungstenite::connect_async(ws_url))
                .await
                .map_err(|_| {
                    log::error!("[cdp_client::connect] WebSocket connect to {ws_url} timed out");
                    format!("WebSocket connect timed out after {WS_CONNECT_TIMEOUT:?}")
                })?
                .map_err(|e| {
                    log::error!("[cdp_client::connect] WebSocket connect error: {e}");
                    format!("WebSocket connect error: {e}")
                })?;
        log::info!("[cdp_client::connect] WebSocket connected to {ws_url}");

        let (mut write, mut read) = ws_stream.split();
        let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<CdpCommand>();
        let pending: PendingMap = Arc::new(Mutex::new(std::collections::HashMap::new()));

        // Writer task — sends CDP commands over WebSocket
        let pending_write = Arc::clone(&pending);
        tokio::spawn(async move {
            log::trace!("[cdp_client::connect] writer task started");
            while let Some(cmd) = cmd_rx.recv().await {
                match cmd {
                    CdpCommand::Send {
                        method,
                        params,
                        response,
                    } => {
                        let id = next_id();
                        let msg = json!({
                            "id": id,
                            "method": method,
                            "params": params,
                        });
                        let msg_str = serde_json::to_string(&msg).unwrap_or_default();
                        log::trace!("[cdp_client::connect] sending CDP message id={id}: {method}");
                        // Insert into pending map BEFORE sending the message.
                        // If we send first and the response arrives before we
                        // insert, the reader task won't find the id and the
                        // response will be lost.
                        pending_write.lock().await.insert(id, response);
                        if write.send(Message::Text(msg_str.into())).await.is_err() {
                            log::error!(
                                "[cdp_client::connect] WebSocket send error for id={id}, method={method}"
                            );
                            // Send failed — remove from pending and notify caller.
                            // A malicious peer can theoretically race an
                            // unsolicited response into the reader first, so
                            // absence is ignored rather than treated as an
                            // invariant violation.
                            drop(
                                pending_write
                                    .lock()
                                    .await
                                    .remove(&id)
                                    .map(|tx| tx.send(Err("WebSocket send error".to_string()))),
                            );
                        }
                    }
                    CdpCommand::Close => {
                        log::debug!("[cdp_client::connect] writer task received Close command");
                        let _ = write.send(Message::Close(None)).await;
                        break;
                    }
                }
            }
            log::trace!("[cdp_client::connect] writer task ended");
        });

        // Reader task — receives CDP responses and events
        let pending_read = pending;
        tokio::spawn(async move {
            log::trace!("[cdp_client::connect] reader task started");
            while let Some(msg) = read.next().await {
                match msg {
                    Ok(Message::Text(text)) => {
                        log::trace!(
                            "[cdp_client::connect] received WebSocket text message ({} bytes)",
                            text.len()
                        );
                        if let Ok(value) = serde_json::from_str::<Value>(&text)
                            && let Some(id) = value.get("id").and_then(serde_json::Value::as_u64)
                        {
                            let mut pending = pending_read.lock().await;
                            if let Some(tx) = pending.remove(&id) {
                                if let Some(error) = value.get("error") {
                                    log::debug!(
                                        "[cdp_client::connect] CDP response id={id} has error: {error}"
                                    );
                                    let _ = tx.send(Err(error.to_string()));
                                } else {
                                    let result =
                                        value.get("result").cloned().unwrap_or(Value::Null);
                                    log::trace!(
                                        "[cdp_client::connect] CDP response id={id} received successfully"
                                    );
                                    let _ = tx.send(Ok(result));
                                }
                            } else {
                                log::warn!(
                                    "[cdp_client::connect] CDP response id={id} has no pending sender"
                                );
                            }
                        }
                        // CDP events (no "id" field) are ignored for now —
                        // they'll be forwarded to event handlers when needed
                    }
                    Ok(Message::Close(_)) => {
                        log::info!("[cdp_client::connect] WebSocket closed by server");
                        break;
                    }
                    Err(e) => {
                        log::warn!("[cdp_client::connect] WebSocket read error: {e}");
                        break;
                    }
                    _ => {}
                }
            }
            // WebSocket closed or errored — fail all pending requests so
            // callers don't hang forever waiting for a response that will
            // never arrive.
            log::debug!("[cdp_client::connect] reader task ending — failing all pending requests");
            let count = {
                let mut pending = pending_read.lock().await;
                let count = pending.len();
                for (_, tx) in pending.drain() {
                    let _ = tx.send(Err("WebSocket connection closed".to_string()));
                }
                drop(pending);
                count
            };
            if count > 0 {
                log::warn!(
                    "[cdp_client::connect] failed {count} pending request(s) due to closed connection"
                );
            }
            log::trace!("[cdp_client::connect] reader task ended");
        });

        Ok(Self { sender: cmd_tx })
    }

    /// Send a CDP command and wait for the response.
    /// Times out after 30 seconds to prevent hanging if the WebView is unresponsive.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the command channel is closed or the request times out after 30 seconds.
    pub async fn send(&self, method: &str, params: Value) -> Result<Value, String> {
        log::trace!("[cdp_client::send] entered with method={method:?}");
        let (tx, rx) = oneshot::channel();
        self.sender
            .send(CdpCommand::Send {
                method: method.to_string(),
                params,
                response: tx,
            })
            .map_err(|e| {
                log::error!(
                    "[cdp_client::send] failed to send command {method:?}: channel closed: {e}"
                );
                "CDP client closed".to_string()
            })?;
        match tokio::time::timeout(send_timeout(), rx).await {
            Ok(Ok(result)) => {
                log::trace!("[cdp_client::send] received response for {method:?}");
                result
            }
            Ok(Err(_)) => {
                log::error!("[cdp_client::send] response channel closed for {method:?}");
                Err("Response channel closed".to_string())
            }
            Err(_) => {
                log::error!("[cdp_client::send] CDP request '{method}' timed out");
                Err(format!(
                    "CDP request '{method}' timed out after {:?}",
                    send_timeout()
                ))
            }
        }
    }

    /// Evaluate a JavaScript expressions in the page.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the Runtime.evaluate command fails or the evaluated JavaScript throws.
    pub async fn evaluate(&self, expression: &str) -> Result<Value, String> {
        log::trace!(
            "[cdp_client::evaluate] entered, expression length: {}",
            expression.len()
        );
        let result = self
            .send(
                "Runtime.evaluate",
                json!({
                    "expression": expression,
                    "returnByValue": true,
                    "awaitPromise": true,
                }),
            )
            .await
            .map_err(|e| {
                log::error!("[cdp_client::evaluate] Runtime.evaluate failed: {e}");
                e
            })?;
        // CDP returns exceptionDetails when the evaluated JS throws.
        // Without this check, callers would see Ok(Null) for a JS exception.
        if let Some(exc) = result.get("exceptionDetails") {
            let desc = exc
                .get("exception")
                .and_then(|e| e.get("description"))
                .and_then(|d| d.as_str())
                .unwrap_or("JavaScript evaluation threw an exception");
            log::error!("[cdp_client::evaluate] JS exception: {desc}");
            return Err(desc.to_string());
        }
        // Return the "result" sub-object (contains type + value).
        Ok(result.get("result").cloned().unwrap_or(Value::Null))
    }

    /// Query a single selector.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the DOM.querySelector command fails.
    pub async fn query_selector(&self, selector: &str) -> Result<Value, String> {
        log::trace!("[cdp_client::query_selector] entered with selector={selector:?}");
        let result = self
            .send("DOM.querySelector", json!({"selector": selector}))
            .await
            .map_err(|e| {
                log::error!("[cdp_client::query_selector] DOM.querySelector failed: {e}");
                e
            })?;
        Ok(result)
    }

    /// Close the CDP connection.
    pub fn close(&self) {
        log::trace!("[cdp_client::close] entered");
        let _ = self.sender.send(CdpCommand::Close);
    }
}

fn next_id() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    COUNTER.fetch_add(1, Ordering::SeqCst)
}

/// CDP request timeout — 30s in production, shortened under `cfg(test)` so
/// timeout paths are exercisable without waiting half a minute. The test
/// value is kept generous: under `cargo llvm-cov` instrumentation with the
/// full suite running in parallel, a healthy request/response roundtrip
/// through the testkit WebSocket can exceed a few hundred ms — a tight
/// timeout turns that scheduling jitter into flaky failures.
///
/// The value lives in a `cfg`-selected constant rather than an `if
/// cfg!(test)` expression: a compile-time-folded branch would leave one arm
/// as dead code that line coverage counts as never executed.
#[cfg(test)]
const SEND_TIMEOUT_MS: u64 = 2_000;
#[cfg(not(test))]
const SEND_TIMEOUT_MS: u64 = 30_000;

const fn send_timeout() -> std::time::Duration {
    std::time::Duration::from_millis(SEND_TIMEOUT_MS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::webview::testkit::{CdpReply, FakeCdp, connect_cdp};
    use serde_json::json;
    use tokio_tungstenite::tungstenite::Message;

    #[tokio::test]
    async fn connect_rejects_non_localhost_urls() {
        for url in [
            "ws://example.com:9222/devtools/page/1",
            "ws://192.168.1.5:9222/",
            "wss://127.0.0.1:9222/",
            "ws://127.0.0.1",
            "http://127.0.0.1:9222/",
        ] {
            let err = CdpClient::connect(url).await.unwrap_err();
            assert!(err.contains("localhost-only"), "unexpected error: {err}");
        }
    }

    #[tokio::test]
    async fn connect_fails_when_endpoint_unreachable() {
        // Port 1 is reserved/closed � the WebSocket handshake must fail.
        let err = CdpClient::connect("ws://127.0.0.1:1/devtools/page/1")
            .await
            .unwrap_err();
        assert!(err.contains("WebSocket connect error"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn send_receives_result_and_error_replies() {
        let (server, client) = connect_cdp().await;
        server.add_rule("ok.method", CdpReply::Result(json!({"value": 42})));
        server.add_rule("bad.method", CdpReply::Error("boom".to_string()));

        let result = client.send("ok.method", json!({})).await.unwrap();
        assert_eq!(result, json!({"value": 42}));

        let err = client.send("bad.method", json!({})).await.unwrap_err();
        assert!(err.contains("boom"), "unexpected error: {err}");

        // The fake saw both requests with their methods.
        let methods: Vec<String> = server
            .requests()
            .iter()
            .filter_map(|r| r.get("method").and_then(Value::as_str).map(str::to_string))
            .collect();
        assert!(methods.contains(&"ok.method".to_string()));
        assert!(methods.contains(&"bad.method".to_string()));
    }

    #[tokio::test]
    async fn evaluate_returns_inner_result_and_handles_exceptions() {
        let (server, client) = connect_cdp().await;
        server.add_rule("good.expr", CdpReply::eval_string("hello"));
        server.add_rule(
            "bad.expr",
            CdpReply::eval_exception("ReferenceError: x is not defined"),
        );
        server.add_rule(
            "noresult.expr",
            CdpReply::Result(json!({"unrelated": true})),
        );

        let result = client.evaluate("good.expr").await.unwrap();
        assert_eq!(result, json!({"value": "hello"}));

        let err = client.evaluate("bad.expr").await.unwrap_err();
        assert!(err.contains("ReferenceError"), "unexpected: {err}");

        // A result object without a "result" key yields Null.
        let result = client.evaluate("noresult.expr").await.unwrap();
        assert_eq!(result, Value::Null);
    }

    #[tokio::test]
    async fn query_selector_uses_dom_method() {
        let (server, client) = connect_cdp().await;
        // Rules are first-match-wins: the specific "#missing" needle must be
        // registered before the generic method needle.
        server.add_rule("#missing", CdpReply::Error("no node".to_string()));
        server.add_rule(
            "DOM.querySelector",
            CdpReply::Result(json!({"nodeId": 7, "backendNodeId": 9})),
        );
        let result = client.query_selector("#btn").await.unwrap();
        assert_eq!(result, json!({"nodeId": 7, "backendNodeId": 9}));

        let err = client.query_selector("#missing").await.unwrap_err();
        assert!(err.contains("no node"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn events_unknown_ids_and_garbage_are_ignored() {
        let (server, client) = connect_cdp().await;
        server.add_rule("ping.expr", CdpReply::eval_bool(true));

        // Server-initiated traffic that must not disturb pending requests:
        // an event (no id), a response with an unknown id, invalid JSON and
        // a binary frame.
        server.send_message(Message::Text(
            json!({"method": "Runtime.consoleAPICalled", "params": {}})
                .to_string()
                .into(),
        ));
        server.send_message(Message::Text(
            json!({"id": 999_999, "result": {}}).to_string().into(),
        ));
        server.send_message(Message::Text("this is not json".into()));
        server.send_message(Message::Binary(vec![1, 2, 3].into()));
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;

        // The connection still works afterwards.
        let result = client.evaluate("ping.expr").await.unwrap();
        assert_eq!(result, json!({"value": true}));
    }

    #[tokio::test]
    async fn pending_requests_fail_when_server_closes() {
        let (server, client) = connect_cdp().await;
        server.add_rule("hang.me", CdpReply::Hang);

        let handle = tokio::spawn(async move { client.send("hang.me", json!({})).await });
        // Give the request time to reach the server and register as pending.
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        server.close_all();

        let err = handle.await.unwrap().unwrap_err();
        assert!(err.contains("connection closed"), "unexpected error: {err}");
    }

    #[tokio::test]
    async fn send_after_close_reports_error() {
        let (server, client) = connect_cdp().await;
        // Graceful WebSocket close from the server side.
        server.close_all();
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;

        // The next send must fail fast � either the write half reports the
        // closed socket or the request times out; both are errors.
        let result = client.send("anything", json!({})).await;
        assert!(result.is_err(), "expected error, got {result:?}");
    }

    #[tokio::test]
    async fn send_queued_behind_close_gets_dropped_sender() {
        let (_server, client) = connect_cdp().await;
        client.close();
        // No await point between close() and send(): the Send command is
        // queued behind Close on the current-thread runtime, then dropped
        // with the channel when the writer exits → RecvError path.
        let err = client.send("anything", json!({})).await.unwrap_err();
        assert_eq!(err, "Response channel closed");
    }

    #[tokio::test]
    async fn send_after_writer_exit_reports_client_closed() {
        let (_server, client) = connect_cdp().await;
        client.close();
        // Let the writer task process Close and drop the command channel.
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        let err = client.send("anything", json!({})).await.unwrap_err();
        assert!(err.contains("CDP client closed"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn send_times_out_when_server_never_replies() {
        let (server, client) = connect_cdp().await;
        server.add_rule("never.answer", CdpReply::Hang);
        let err = client.send("never.answer", json!({})).await.unwrap_err();
        assert!(err.contains("timed out"), "unexpected: {err}");
    }

    #[tokio::test]
    async fn protocol_error_from_server_ends_connection() {
        let (server, client) = connect_cdp().await;
        server.add_rule("before.raw", CdpReply::eval_bool(true));
        // Raw bytes that are not a valid WebSocket frame � client read error.
        server.send_raw(b"\x83\x05hello");
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;

        // The reader task is gone; pending/subsequent sends fail.
        let result = client.send("after.raw", json!({})).await;
        assert!(result.is_err(), "expected error, got {result:?}");

        // evaluate() propagates the failure too.
        let result = client.evaluate("before.raw").await;
        assert!(result.is_err(), "expected error, got {result:?}");
    }

    #[tokio::test]
    async fn localhost_hostname_is_accepted() {
        let server = FakeCdp::start().await;
        // `expect` runs unconditionally (unlike a lazy `assert!` message
        // argument) and still surfaces the connect error on failure.
        let _client =
            CdpClient::connect(&format!("ws://localhost:{}/devtools/page/1", server.port()))
                .await
                .expect("localhost ws url rejected");
    }
}
