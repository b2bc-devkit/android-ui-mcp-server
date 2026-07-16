//! Chrome DevTools Protocol client — WebSocket + JSON-RPC for WebView automation.
//!
//! Replaces `src/webview/chromeDevTools.ts`. Connects to the WebView's
//! debugging port (discovered via `adb shell cat /proc/net/unix | grep webview_devtools`)
//! and sends CDP commands (Runtime.evaluate, DOM.querySelector, etc.).
//!
//! Uses `tokio-tungstenite` for WebSocket transport instead of the `ws` Node package.

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot, Mutex};
use tokio_tungstenite::tungstenite::Message;

/// Pending CDP response channels keyed by message ID.
type PendingMap =
    Arc<Mutex<std::collections::HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

/// CDP client — manages a WebSocket connection to a Chrome/WebView debugging port.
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
    pub async fn connect(ws_url: &str) -> Result<Self, String> {
        if !ws_url.starts_with("ws://127.0.0.1:")
            && !ws_url.starts_with("ws://[::1]:")
            && !ws_url.starts_with("ws://localhost:")
        {
            return Err(format!(
                "CDP WebSocket URL must be localhost-only, got: {ws_url}"
            ));
        }
        let (ws_stream, _) = tokio_tungstenite::connect_async(ws_url)
            .await
            .map_err(|e| format!("WebSocket connect error: {e}"))?;

        let (mut write, mut read) = ws_stream.split();
        let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<CdpCommand>();
        let pending: PendingMap = Arc::new(Mutex::new(std::collections::HashMap::new()));

        // Writer task — sends CDP commands over WebSocket
        let pending_write = pending.clone();
        tokio::spawn(async move {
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
                        // Insert into pending map BEFORE sending the message.
                        // If we send first and the response arrives before we
                        // insert, the reader task won't find the id and the
                        // response will be lost.
                        pending_write.lock().await.insert(id, response);
                        if write.send(Message::Text(msg_str.into())).await.is_err() {
                            // Send failed — remove from pending and notify caller.
                            let tx = pending_write.lock().await.remove(&id);
                            if let Some(tx) = tx {
                                let _ = tx.send(Err("WebSocket send error".to_string()));
                            }
                        }
                    }
                    CdpCommand::Close => {
                        let _ = write.send(Message::Close(None)).await;
                        break;
                    }
                }
            }
        });

        // Reader task — receives CDP responses and events
        let pending_read = pending;
        tokio::spawn(async move {
            while let Some(msg) = read.next().await {
                match msg {
                    Ok(Message::Text(text)) => {
                        if let Ok(value) = serde_json::from_str::<Value>(&text) {
                            if let Some(id) = value.get("id").and_then(serde_json::Value::as_u64) {
                                let mut pending = pending_read.lock().await;
                                if let Some(tx) = pending.remove(&id) {
                                    if let Some(error) = value.get("error") {
                                        let _ = tx.send(Err(error.to_string()));
                                    } else {
                                        let result =
                                            value.get("result").cloned().unwrap_or(Value::Null);
                                        let _ = tx.send(Ok(result));
                                    }
                                }
                            }
                            // CDP events (no "id" field) are ignored for now —
                            // they'll be forwarded to event handlers when needed
                        }
                    }
                    Ok(Message::Close(_)) | Err(_) => break,
                    _ => {}
                }
            }
            // WebSocket closed or errored — fail all pending requests so
            // callers don't hang forever waiting for a response that will
            // never arrive.
            let mut pending = pending_read.lock().await;
            for (_, tx) in pending.drain() {
                let _ = tx.send(Err("WebSocket connection closed".to_string()));
            }
        });

        Ok(Self { sender: cmd_tx })
    }

    /// Send a CDP command and wait for the response.
    /// Times out after 30 seconds to prevent hanging if the WebView is unresponsive.
    pub async fn send(&self, method: &str, params: Value) -> Result<Value, String> {
        let (tx, rx) = oneshot::channel();
        self.sender
            .send(CdpCommand::Send {
                method: method.to_string(),
                params,
                response: tx,
            })
            .map_err(|_| "CDP client closed".to_string())?;
        match tokio::time::timeout(std::time::Duration::from_secs(30), rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err("Response channel closed".to_string()),
            Err(_) => Err(format!("CDP request '{method}' timed out after 30s")),
        }
    }

    /// Evaluate a JavaScript expression in the page.
    pub async fn evaluate(&self, expression: &str) -> Result<Value, String> {
        let result = self
            .send(
                "Runtime.evaluate",
                json!({
                    "expression": expression,
                    "returnByValue": true,
                    "awaitPromise": true,
                }),
            )
            .await?;
        // CDP returns exceptionDetails when the evaluated JS throws.
        // Without this check, callers would see Ok(Null) for a JS exception.
        if let Some(exc) = result.get("exceptionDetails") {
            let desc = exc
                .get("exception")
                .and_then(|e| e.get("description"))
                .and_then(|d| d.as_str())
                .unwrap_or("JavaScript evaluation threw an exception");
            return Err(desc.to_string());
        }
        // Return the "result" sub-object (contains type + value).
        Ok(result.get("result").cloned().unwrap_or(Value::Null))
    }

    /// Query a single selector.
    pub async fn query_selector(&self, selector: &str) -> Result<Value, String> {
        let result = self
            .send("DOM.querySelector", json!({"selector": selector}))
            .await?;
        Ok(result)
    }

    /// Close the CDP connection.
    pub fn close(&self) {
        let _ = self.sender.send(CdpCommand::Close);
    }
}

fn next_id() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    COUNTER.fetch_add(1, Ordering::SeqCst)
}
