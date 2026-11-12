//! Non-Windows e2e transport for the Tauri IPC surface.
//!
//! On Windows the e2e suite attaches to the app's WebView2 via CDP
//! (`--remote-debugging-port`). WKWebView (macOS) and WebKitGTK (Linux) have
//! no equivalent remote-debugging protocol, so when `ANDROID_MCP_E2E_CDP_PORT`
//! is set on those platforms the app instead exposes the *same* command
//! surface over a newline-delimited JSON socket on `127.0.0.1:<port>`.
//! The Playwright harness (`e2e/ui-bridge.ts`) proxies
//! `window.__TAURI_INTERNALS__.invoke` calls from a Chromium page to this
//! socket and routes channel pushes back into the page.
//!
//! Wire protocol (one JSON object per line, both directions):
//!   request:   `{"id": 7, "cmd": "ui_command", "args": { ... }}`
//!   response:  `{"id": 7, "ok": <json>}`  or  `{"id": 7, "err": "message"}`
//!   push:      `{"ch": "<callback-id>", "seq": 12, "data": <json>}`
//!
//! Channel arguments arrive as `"__CHANNEL__:<callback-id>"` strings inside
//! `args` (the same marker `@tauri-apps/api` serializes `Channel` instances
//! to). Pushes for a given channel carry a monotonically increasing `seq`,
//! matching the `{index, message}` ordering guarantee Tauri's Channel gives
//! the frontend.

use crate::commands::{
    AppRuntime, UiEvent, UiRequest, is_valid_serial, request_app_shutdown_inner,
    start_live_preview_inner, subscribe_ui_events_inner, ui_command_inner,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

const CHANNEL_PREFIX: &str = "__CHANNEL__:";

/// Listen on `127.0.0.1:port` forever, spawning a task per connection.
/// Returns only on bind failure — the task is tied to the app lifecycle.
pub(crate) async fn serve(runtime: AppRuntime, port: u16) {
    let listener = match TcpListener::bind(("127.0.0.1", port)).await {
        Ok(listener) => listener,
        Err(error) => {
            log::error!("[e2e-bridge] failed to bind 127.0.0.1:{port}: {error}");
            return;
        }
    };
    log::warn!("[e2e-bridge] UI IPC bridge listening on 127.0.0.1:{port}");
    loop {
        match listener.accept().await {
            Ok((stream, peer)) => {
                log::debug!("[e2e-bridge] connection from {peer}");
                let runtime = runtime.clone();
                tauri::async_runtime::spawn(handle_connection(stream, runtime));
            }
            Err(error) => {
                log::error!("[e2e-bridge] accept failed: {error}");
                break;
            }
        }
    }
}

#[derive(Debug, Deserialize)]
struct BridgeRequest {
    id: u64,
    cmd: String,
    #[serde(default)]
    args: Value,
}

/// Ordered push sink for one Tauri `Channel` — assigns a per-channel `seq`
/// and writes `{ch, seq, data}` frames through the connection's writer queue.
struct ChannelWriter {
    id: String,
    seq: AtomicU64,
    tx: mpsc::UnboundedSender<String>,
}

impl ChannelWriter {
    fn send(&self, data: Value) -> bool {
        let seq = self.seq.fetch_add(1, Ordering::SeqCst);
        self.tx
            .send(json!({ "ch": self.id, "seq": seq, "data": data }).to_string())
            .is_ok()
    }
}

/// Extract a channel callback id from an argument serialized by
/// `@tauri-apps/api` (`Channel` → `"__CHANNEL__:<id>"`).
fn channel_id(args: &Value, key: &str) -> Result<String, String> {
    args.get(key)
        .and_then(Value::as_str)
        .and_then(|value| value.strip_prefix(CHANNEL_PREFIX))
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("channel argument '{key}' is missing or invalid"))
}

#[expect(
    clippy::too_many_lines,
    reason = "single linear dispatch mirroring the Tauri invoke handler one command at a time"
)]
async fn dispatch(
    runtime: &AppRuntime,
    cmd: &str,
    args: &Value,
    push_tx: &mpsc::UnboundedSender<String>,
) -> Result<Value, String> {
    if runtime.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    match cmd {
        "get_bootstrap" => Ok(runtime.diagnostics.build_bootstrap_payload().await),
        "get_snapshot" => serde_json::to_value(runtime.diagnostics.build_snapshot().await)
            .map_err(|error| error.to_string()),
        "get_adb_runtime" => serde_json::to_value(runtime.diagnostics.build_adb_runtime().await)
            .map_err(|error| error.to_string()),
        "list_tools" => {
            serde_json::to_value(
                runtime
                    .registry
                    .list_definitions()
                    .iter()
                    .map(|definition| {
                        json!({ "name": definition.name, "description": definition.description })
                    })
                    .collect::<Vec<_>>(),
            )
            .map_err(|error| error.to_string())
        }
        "ui_command" => {
            let request: UiRequest =
                serde_json::from_value(args.get("request").cloned().unwrap_or(Value::Null))
                    .map_err(|error| format!("invalid ui_command request: {error}"))?;
            ui_command_inner(runtime, request).await
        }
        "subscribe_ui_events" => {
            let id = channel_id(args, "channel")?;
            let writer = Arc::new(ChannelWriter {
                id,
                seq: AtomicU64::new(0),
                tx: push_tx.clone(),
            });
            subscribe_ui_events_inner(
                runtime,
                Arc::new(move |event: UiEvent| {
                    let data = serde_json::to_value(&event).unwrap_or(Value::Null);
                    writer.send(data)
                }),
            )
            .await?;
            Ok(Value::Null)
        }
        "request_app_shutdown" => {
            request_app_shutdown_inner(runtime).await?;
            Ok(Value::Null)
        }
        "start_live_preview" => {
            let serial = args
                .get("serial")
                .and_then(Value::as_str)
                .ok_or("serial is required")?
                .to_string();
            let id = channel_id(args, "channel")?;
            let writer = Arc::new(ChannelWriter {
                id,
                seq: AtomicU64::new(0),
                tx: push_tx.clone(),
            });
            let info = start_live_preview_inner(
                runtime,
                &serial,
                Arc::new(move |bytes: Vec<u8>| {
                    // Vec<u8> serializes to a JSON number array — the frontend
                    // accepts `number[]` as a LivePreviewFrameData payload.
                    writer.send(json!(bytes))
                }),
            )
            .await?;
            serde_json::to_value(info).map_err(|error| error.to_string())
        }
        "stop_live_preview" => {
            scrcpy_call(runtime, args, |scrcpy, serial| async move {
                scrcpy.stop(&serial).await
            })
            .await
        }
        "inject_back" => {
            scrcpy_call(runtime, args, |scrcpy, serial| async move {
                scrcpy.inject_back(&serial).await
            })
            .await
        }
        "inject_home" => {
            scrcpy_call(runtime, args, |scrcpy, serial| async move {
                scrcpy.inject_home(&serial).await
            })
            .await
        }
        "inject_app_switch" => {
            scrcpy_call(runtime, args, |scrcpy, serial| async move {
                scrcpy.inject_app_switch(&serial).await
            })
            .await
        }
        "inject_power" => {
            scrcpy_call(runtime, args, |scrcpy, serial| async move {
                scrcpy.inject_power(&serial).await
            })
            .await
        }
        "inject_volume_up" => {
            scrcpy_call(runtime, args, |scrcpy, serial| async move {
                scrcpy.inject_volume_up(&serial).await
            })
            .await
        }
        "inject_volume_down" => {
            scrcpy_call(runtime, args, |scrcpy, serial| async move {
                scrcpy.inject_volume_down(&serial).await
            })
            .await
        }
        "inject_screenshot" => {
            scrcpy_call(runtime, args, |scrcpy, serial| async move {
                scrcpy.inject_screenshot(&serial).await
            })
            .await
        }
        "rotate_device" => {
            scrcpy_call(runtime, args, |scrcpy, serial| async move {
                scrcpy.rotate_device(&serial).await
            })
            .await
        }
        "screen_on" => {
            scrcpy_call(runtime, args, |scrcpy, serial| async move {
                scrcpy.screen_on(&serial).await
            })
            .await
        }
        "screen_off" => {
            scrcpy_call(runtime, args, |scrcpy, serial| async move {
                scrcpy.screen_off(&serial).await
            })
            .await
        }
        "request_keyframe" => {
            scrcpy_call(runtime, args, |scrcpy, serial| async move {
                scrcpy.reset_video(&serial).await
            })
            .await
        }
        "inject_touch" => {
            let serial = args
                .get("serial")
                .and_then(Value::as_str)
                .ok_or("serial is required")?;
            if !is_valid_serial(serial) {
                return Err("Invalid serial format".to_string());
            }
            let input: crate::commands::TouchInput =
                serde_json::from_value(args.get("input").cloned().unwrap_or(Value::Null))
                    .map_err(|error| format!("invalid touch input: {error}"))?;
            let action = match input.action.as_str() {
                "down" => mcp_server::scrcpy::TouchAction::Down,
                "move" => mcp_server::scrcpy::TouchAction::Move,
                "up" => mcp_server::scrcpy::TouchAction::Up,
                "cancel" => mcp_server::scrcpy::TouchAction::Cancel,
                other => return Err(format!("Invalid touch action: {other}")),
            };
            let touch = mcp_server::scrcpy::LivePreviewTouchInput {
                action,
                x: input.x,
                y: input.y,
            };
            runtime.scrcpy.inject_touch(serial, touch).await?;
            Ok(Value::Null)
        }
        _ => Err(format!("unsupported e2e bridge command: {cmd}")),
    }
}

/// Shared boilerplate for the scrcpy key-injection commands: extract +
/// validate `serial`, run the session-manager call, return `null` on success.
async fn scrcpy_call<F, Fut>(runtime: &AppRuntime, args: &Value, call: F) -> Result<Value, String>
where
    F: FnOnce(&'static mcp_server::scrcpy::ScrcpySessionManager, String) -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    let serial = args
        .get("serial")
        .and_then(Value::as_str)
        .ok_or("serial is required")?
        .to_string();
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    call(runtime.scrcpy, serial).await?;
    Ok(Value::Null)
}

async fn handle_connection(stream: TcpStream, runtime: AppRuntime) {
    let (reader, mut writer) = stream.into_split();
    // All outbound frames (responses + channel pushes) go through this queue
    // so a single task owns the write half and lines never interleave.
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
    let writer_task = tauri::async_runtime::spawn(async move {
        while let Some(line) = out_rx.recv().await {
            if writer.write_all(line.as_bytes()).await.is_err()
                || writer.write_all(b"\n").await.is_err()
            {
                break;
            }
        }
    });

    let mut lines = BufReader::new(reader).lines();
    loop {
        let Ok(Some(line)) = lines.next_line().await else {
            break;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let request: BridgeRequest = match serde_json::from_str(trimmed) {
            Ok(request) => request,
            Err(error) => {
                let _ = out_tx.send(
                    json!({ "id": 0, "err": format!("invalid request: {error}") }).to_string(),
                );
                continue;
            }
        };
        let runtime = runtime.clone();
        let out_tx = out_tx.clone();
        tauri::async_runtime::spawn(async move {
            let response = match dispatch(&runtime, &request.cmd, &request.args, &out_tx).await {
                Ok(value) => json!({ "id": request.id, "ok": value }),
                Err(error) => json!({ "id": request.id, "err": error }),
            };
            let _ = out_tx.send(response.to_string());
        });
    }

    drop(out_tx);
    let _ = writer_task.await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_id_extracts_callback_id() {
        let args = json!({ "channel": "__CHANNEL__:42" });
        assert_eq!(channel_id(&args, "channel").as_deref(), Ok("42"));
    }

    #[test]
    fn channel_id_rejects_missing_and_invalid() {
        assert!(channel_id(&json!({}), "channel").is_err());
        assert!(channel_id(&json!({ "channel": "nope" }), "channel").is_err());
        assert!(channel_id(&json!({ "channel": 7 }), "channel").is_err());
    }

    #[test]
    fn channel_writer_assigns_monotonic_seq() {
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        let writer = ChannelWriter {
            id: "9".to_string(),
            seq: AtomicU64::new(0),
            tx,
        };
        assert!(writer.send(json!({"a": 1})));
        assert!(writer.send(json!({"a": 2})));
        let first: Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
        let second: Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
        assert_eq!(first["seq"], 0);
        assert_eq!(second["seq"], 1);
        assert_eq!(first["ch"], "9");
    }

    /// Regression guard: the wire marker must stay identical to what
    /// `@tauri-apps/api` produces in `Channel.toJSON()`.
    #[test]
    fn channel_prefix_matches_tauri_ipc_marker() {
        assert_eq!(CHANNEL_PREFIX, "__CHANNEL__:");
    }
}
