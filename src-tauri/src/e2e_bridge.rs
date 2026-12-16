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

/// Drains the outbound queue into `writer` until the queue closes or a write
/// fails. Split out of `handle_connection` so the write-failure edge is
/// unit-testable without a socket (any `AsyncWrite` works).
async fn drain_outbound<W>(writer: &mut W, out_rx: &mut mpsc::UnboundedReceiver<String>)
where
    W: tokio::io::AsyncWrite + Unpin,
{
    while let Some(line) = out_rx.recv().await {
        if writer.write_all(line.as_bytes()).await.is_err()
            || writer.write_all(b"\n").await.is_err()
        {
            break;
        }
    }
}

async fn handle_connection(stream: TcpStream, runtime: AppRuntime) {
    let (reader, mut writer) = stream.into_split();
    // All outbound frames (responses + channel pushes) go through this queue
    // so a single task owns the write half and lines never interleave.
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
    let writer_task = tauri::async_runtime::spawn(async move {
        drain_outbound(&mut writer, &mut out_rx).await;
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
    // `std::sync::Mutex` test locks are deliberately held across `.await`s —
    // that is the serialization they provide (mirrors commands.rs tests).
    #![expect(
        clippy::await_holding_lock,
        reason = "test locks are held across awaits on purpose; they serialize process-global state for the entire test"
    )]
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

    fn bridge_runtime() -> (AppRuntime, Arc<std::sync::Mutex<Vec<i32>>>) {
        let codes = Arc::new(std::sync::Mutex::new(Vec::new()));
        let spy: Arc<dyn Fn(i32) + Send + Sync> = {
            let codes = Arc::clone(&codes);
            Arc::new(move |code: i32| codes.lock().unwrap().push(code))
        };
        (AppRuntime::for_test(spy), codes)
    }

    /// Poll `f` until it returns `Some`, with a hard deadline — bridge
    /// traffic runs on Tauri's async runtime, so responses are
    /// asynchronous even for commands that dispatch synchronously.
    async fn wait_for<T>(deadline: std::time::Duration, mut f: impl FnMut() -> Option<T>) -> T {
        let start = std::time::Instant::now();
        loop {
            if let Some(value) = f() {
                return value;
            }
            assert!(
                start.elapsed() < deadline,
                "timed out waiting for bridge response"
            );
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }

    #[tokio::test]
    async fn dispatch_read_commands_return_ok() {
        let (runtime, _codes) = bridge_runtime();
        let (tx, _rx) = mpsc::unbounded_channel();
        for cmd in [
            "get_bootstrap",
            "get_snapshot",
            "get_adb_runtime",
            "list_tools",
        ] {
            let result = dispatch(&runtime, cmd, &json!({}), &tx).await;
            assert!(result.is_ok(), "{cmd}: {result:?}");
        }
    }

    #[tokio::test]
    async fn dispatch_rejects_when_shutting_down() {
        let (runtime, _codes) = bridge_runtime();
        assert!(runtime.request_shutdown());
        let (tx, _rx) = mpsc::unbounded_channel();
        let err = dispatch(&runtime, "get_snapshot", &json!({}), &tx)
            .await
            .unwrap_err();
        assert_eq!(err, "Application is shutting down");
    }

    #[tokio::test]
    async fn dispatch_ui_command_validates_and_runs() {
        let (runtime, _codes) = bridge_runtime();
        let (tx, _rx) = mpsc::unbounded_channel();
        let err = dispatch(&runtime, "ui_command", &json!({"request": "nope"}), &tx)
            .await
            .unwrap_err();
        assert!(err.contains("invalid ui_command request"), "{err}");
        let ok = dispatch(
            &runtime,
            "ui_command",
            &json!({"request": {"operation": "uiautomator.status"}}),
            &tx,
        )
        .await
        .unwrap();
        assert_eq!(ok["success"], true);
    }

    #[tokio::test]
    async fn dispatch_subscribe_ui_events_pushes_through_channel() {
        let (runtime, _codes) = bridge_runtime();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let err = dispatch(&runtime, "subscribe_ui_events", &json!({}), &tx)
            .await
            .unwrap_err();
        assert!(err.contains("channel"), "{err}");
        let ok = dispatch(
            &runtime,
            "subscribe_ui_events",
            &json!({"channel": "__CHANNEL__:7"}),
            &tx,
        )
        .await
        .unwrap();
        assert!(ok.is_null());
        let push: Value = serde_json::from_str(
            &tokio::time::timeout(std::time::Duration::from_secs(5), rx.recv())
                .await
                .expect("initial channel push")
                .unwrap(),
        )
        .unwrap();
        assert_eq!(push["ch"], "7");
        assert_eq!(push["seq"], 0);
        assert!(push["data"].is_object(), "{push}");
    }

    #[tokio::test]
    async fn dispatch_request_app_shutdown_exits_with_code_zero() {
        // The spawned cleanup task calls `stop_all` on the global scrcpy
        // session manager — serialize against other scrcpy users.
        let _scrcpy_guard = mcp_server::testutil::scrcpy_test_lock();
        let (runtime, codes) = bridge_runtime();
        let (tx, _rx) = mpsc::unbounded_channel();
        let ok = dispatch(&runtime, "request_app_shutdown", &json!({}), &tx)
            .await
            .unwrap();
        assert!(ok.is_null());
        wait_for(std::time::Duration::from_secs(30), || {
            let guard = codes.lock().unwrap();
            (!guard.is_empty()).then(|| guard.clone())
        })
        .await;
        assert_eq!(codes.lock().unwrap().as_slice(), &[0]);
    }

    #[tokio::test]
    async fn dispatch_scrcpy_commands_validate_serial() {
        // `scrcpy_call` reaches the global session manager.
        let _scrcpy_guard = mcp_server::testutil::scrcpy_test_lock();
        let (runtime, _codes) = bridge_runtime();
        let (tx, _rx) = mpsc::unbounded_channel();
        for cmd in [
            "stop_live_preview",
            "inject_back",
            "inject_home",
            "inject_app_switch",
            "inject_power",
            "inject_volume_up",
            "inject_volume_down",
            "inject_screenshot",
            "rotate_device",
            "screen_on",
            "screen_off",
            "request_keyframe",
        ] {
            let err = dispatch(&runtime, cmd, &json!({}), &tx).await.unwrap_err();
            assert!(err.contains("serial"), "{cmd}: {err}");
            let err = dispatch(&runtime, cmd, &json!({"serial": "bad\nserial"}), &tx)
                .await
                .unwrap_err();
            assert_eq!(err, "Invalid serial format", "{cmd}");
        }
        // `stop` is idempotent for absent sessions — exercises the
        // `scrcpy_call` success tail.
        let ok = dispatch(
            &runtime,
            "stop_live_preview",
            &json!({"serial": "emulator-5554"}),
            &tx,
        )
        .await
        .unwrap();
        assert!(ok.is_null());
        // Every other scrcpy command with a valid serial reaches the
        // session-manager closure body, then propagates its "no session"
        // error through `?`.
        for cmd in [
            "inject_back",
            "inject_home",
            "inject_app_switch",
            "inject_power",
            "inject_volume_up",
            "inject_volume_down",
            "inject_screenshot",
            "rotate_device",
            "screen_on",
            "screen_off",
            "request_keyframe",
        ] {
            let err = dispatch(&runtime, cmd, &json!({"serial": "emulator-5554"}), &tx)
                .await
                .unwrap_err();
            assert_ne!(err, "", "{cmd}");
        }
    }

    #[tokio::test]
    async fn dispatch_inject_touch_validates_input() {
        let _scrcpy_guard = mcp_server::testutil::scrcpy_test_lock();
        let (runtime, _codes) = bridge_runtime();
        let (tx, _rx) = mpsc::unbounded_channel();
        assert!(
            dispatch(&runtime, "inject_touch", &json!({}), &tx)
                .await
                .is_err()
        );
        let err = dispatch(
            &runtime,
            "inject_touch",
            &json!({"serial": "bad\nserial"}),
            &tx,
        )
        .await
        .unwrap_err();
        assert_eq!(err, "Invalid serial format");
        let err = dispatch(
            &runtime,
            "inject_touch",
            &json!({"serial": "emulator-5554", "input": "nope"}),
            &tx,
        )
        .await
        .unwrap_err();
        assert!(err.contains("invalid touch input"), "{err}");
        let err = dispatch(
            &runtime,
            "inject_touch",
            &json!({"serial": "emulator-5554", "input": {"action": "hover", "x": 1, "y": 2}}),
            &tx,
        )
        .await
        .unwrap_err();
        assert!(err.contains("Invalid touch action"), "{err}");
        // A valid touch on a missing session propagates the scrcpy error.
        for action in ["down", "move", "up", "cancel"] {
            let err = dispatch(
                &runtime,
                "inject_touch",
                &json!({"serial": "emulator-5554", "input": {"action": action, "x": 1, "y": 2}}),
                &tx,
            )
            .await
            .unwrap_err();
            assert_ne!(err, "", "{action}");
        }
    }

    #[tokio::test]
    async fn dispatch_live_preview_and_unknown_command_arms() {
        // `start_live_preview_inner`/`scrcpy_call` use the global manager
        // and per-serial locks — serialize against concurrent scrcpy tests.
        let _scrcpy_guard = mcp_server::testutil::scrcpy_test_lock();
        let (runtime, _codes) = bridge_runtime();
        let (tx, _rx) = mpsc::unbounded_channel();
        let err = dispatch(&runtime, "start_live_preview", &json!({}), &tx)
            .await
            .unwrap_err();
        assert!(err.contains("serial"), "{err}");
        let err = dispatch(
            &runtime,
            "start_live_preview",
            &json!({"serial": "emulator-5554"}),
            &tx,
        )
        .await
        .unwrap_err();
        assert!(err.contains("channel"), "{err}");
        // `scrcpy.start` on a live manager would poll the dead test ADB port
        // until DEVICE_READY_TIMEOUT — and mcp-server is a dependency here,
        // so its cfg(test) short constants are off (120 s). Latching the
        // manager shutdown flag makes `start` fail instantly instead; the
        // arm's `?`-error propagation is still covered.
        let scrcpy = mcp_server::scrcpy::scrcpy();
        scrcpy.clear_shutdown_for_test();
        scrcpy.stop_all().await;
        let err = dispatch(
            &runtime,
            "start_live_preview",
            &json!({"serial": "emulator-5554", "channel": "__CHANNEL__:3"}),
            &tx,
        )
        .await
        .unwrap_err();
        assert_ne!(err, "");
        scrcpy.clear_shutdown_for_test();
        let err = dispatch(&runtime, "no_such_cmd", &json!({}), &tx)
            .await
            .unwrap_err();
        assert_eq!(err, "unsupported e2e bridge command: no_such_cmd");
    }

    #[tokio::test]
    async fn serve_returns_on_bind_failure() {
        let (runtime, _codes) = bridge_runtime();
        let occupied = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = occupied.local_addr().unwrap().port();
        // `serve` must return (not hang) when the port is taken.
        tokio::time::timeout(std::time::Duration::from_secs(5), serve(runtime, port))
            .await
            .expect("serve should return on bind failure");
    }

    /// End-to-end framing check: real TCP client ↔ `serve` →
    /// `handle_connection` — covers request parsing, per-request dispatch
    /// tasks, error frames, channel pushes, and the EOF exit path.
    #[tokio::test]
    async fn serve_roundtrips_requests_and_pushes() {
        // The `inject_touch` request reaches the global scrcpy manager.
        let _scrcpy_guard = mcp_server::testutil::scrcpy_test_lock();
        let (runtime, _codes) = bridge_runtime();
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = probe.local_addr().unwrap().port();
        drop(probe);
        tauri::async_runtime::spawn(serve(runtime, port));

        // Wait for the listener to come up, then connect.
        let stream = wait_for(std::time::Duration::from_secs(10), || {
            std::net::TcpStream::connect(("127.0.0.1", port)).ok()
        })
        .await;
        stream.set_nonblocking(true).unwrap();
        let stream = TcpStream::from_std(stream).unwrap();
        let (reader, mut writer) = stream.into_split();
        let mut lines = BufReader::new(reader).lines();

        writer
            .write_all(b"\nnot json\n{\"id\":1,\"cmd\":\"get_snapshot\"}\n")
            .await
            .unwrap();
        writer
            .write_all(
                b"{\"id\":2,\"cmd\":\"bogus_cmd\",\"args\":{}}\n\
                  {\"id\":3,\"cmd\":\"inject_touch\",\"args\":{\"serial\":\"emulator-5554\",\"input\":{\"action\":\"down\",\"x\":0,\"y\":0}}}\n\
                  {\"id\":4,\"cmd\":\"subscribe_ui_events\",\"args\":{\"channel\":\"__CHANNEL__:9\"}}\n",
            )
            .await
            .unwrap();

        // Responses are produced by per-request tasks — unordered. Collect
        // until every request id and a channel push have arrived.
        let mut seen_ids = std::collections::BTreeMap::<u64, Value>::new();
        let mut saw_push = false;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while (seen_ids.len() < 5 || !saw_push) && std::time::Instant::now() < deadline {
            let line = tokio::time::timeout(std::time::Duration::from_secs(5), lines.next_line())
                .await
                .expect("bridge response line")
                .expect("read error")
                .expect("connection closed early");
            let frame: Value = serde_json::from_str(&line).unwrap();
            if frame.get("ch").is_some() {
                assert_eq!(frame["ch"], "9");
                saw_push = true;
            } else {
                seen_ids.insert(frame["id"].as_u64().unwrap(), frame);
            }
        }
        // `assert!` formats its message lazily — keep every frame index on
        // the predicate line so the lazy message args cannot leave a
        // never-evaluated line.
        assert!(seen_ids[&0]["err"].is_string());
        assert!(seen_ids[&1].get("ok").is_some());
        let unsupported = seen_ids[&2]["err"].as_str().unwrap_or_default();
        assert!(unsupported.contains("unsupported"), "{unsupported}");
        assert!(seen_ids[&3]["err"].is_string());
        assert!(seen_ids[&4].get("ok").is_some());
        assert!(saw_push, "no channel push arrived");

        // EOF path: closing the writer ends the read loop; the
        // connection task drains the outbound queue and exits.
        writer.shutdown().await.unwrap();
        drop(writer);
    }

    /// A client that disconnects right after a request → `handle_connection`'s
    /// read loop breaks on EOF, `drop(out_tx)` runs, the writer task drains
    /// and the function returns (unreachable in `serve_roundtrips` because the
    /// ui-events forwarder keeps an `out_tx` clone alive for the runtime's
    /// lifetime).
    #[tokio::test]
    async fn handle_connection_returns_when_client_disconnects() {
        let _scrcpy_guard = mcp_server::testutil::scrcpy_test_lock();
        let (runtime, _codes) = bridge_runtime();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let accept = tauri::async_runtime::spawn(async move { listener.accept().await.unwrap().0 });
        let client = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        let server = accept.await.unwrap();
        let handle = tauri::async_runtime::spawn(handle_connection(server, runtime));
        drop(client);
        tokio::time::timeout(std::time::Duration::from_secs(10), handle)
            .await
            .expect("handle_connection never returned")
            .expect("task panicked");
    }

    /// A writer that fails every write → `drain_outbound` breaks out after the
    /// first queued line (the write-failure edge).
    struct FailingWriter;
    impl tokio::io::AsyncWrite for FailingWriter {
        fn poll_write(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
            _buf: &[u8],
        ) -> std::task::Poll<std::io::Result<usize>> {
            std::task::Poll::Ready(Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "test writer always fails",
            )))
        }
        fn poll_flush(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Ok(()))
        }
        fn poll_shutdown(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Ok(()))
        }
    }

    #[tokio::test]
    async fn drain_outbound_breaks_on_write_failure() {
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        tx.send("one".to_string()).unwrap();
        tx.send("two".to_string()).unwrap();
        let mut writer = FailingWriter;
        drain_outbound(&mut writer, &mut rx).await;
        // The failed write broke the loop — the second line was never read.
        assert_eq!(rx.recv().await.as_deref(), Some("two"));
        // Exercise the flush/shutdown impls too — they never fail.
        writer.flush().await.unwrap();
        writer.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn drain_outbound_runs_queue_empty() {
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        tx.send("hello".to_string()).unwrap();
        drop(tx);
        let mut sink = Vec::<u8>::new();
        drain_outbound(&mut sink, &mut rx).await;
        assert_eq!(sink, b"hello\n");
    }
}
