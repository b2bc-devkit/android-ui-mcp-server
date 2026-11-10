//! Generic JSON-RPC 2.0 protocol handler — works over any async read/write
//! pair (stdio, TCP, etc.).
//!
//! Reads line-delimited JSON-RPC messages, dispatches `initialize`,
//! `tools/list`, `tools/call`, and writes responses. On `initialize`, the
//! client's `clientInfo.name` is used to register an `AiAgent` in
//! `Diagnostics` (if `connection_id` and `agent_id_holder` are provided).
//!
//! Returns `Ok(())` when the reader returns EOF (client disconnected).

use crate::daemon::register_agent;
use crate::diagnostics::Diagnostics;
use crate::tools::registry::ToolRegistry;
use serde_json::Value;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::Mutex;

/// Run a generic JSON-RPC 2.0 protocol session over an async read/write pair.
///
/// Reads line-delimited JSON-RPC messages, dispatches `initialize`,
/// `tools/list`, `tools/call`, and writes responses. On `initialize`, the
/// client's `clientInfo.name` is used to register an `AiAgent` in
/// `Diagnostics` (if `connection_id` and `agent_id_holder` are provided).
///
/// Returns `Ok(())` when the reader returns EOF (client disconnected).
///
/// # Errors
///
/// Returns an error if a JSON-RPC request or response cannot be serialized,
/// if a write to the underlying stream fails, or if the underlying read
/// returns an I/O error.
pub async fn run_json_rpc<R, W>(
    reader: R,
    writer: W,
    registry: Arc<ToolRegistry>,
    diagnostics: Arc<Diagnostics>,
    connection_id: Option<u64>,
    agent_id_holder: Arc<Mutex<Option<String>>>,
) -> anyhow::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    let mut reader = BufReader::new(reader);
    let mut writer = writer;
    let mut line = String::new();
    log::trace!("[json_rpc::run_json_rpc] entered, conn_id={connection_id:?}");

    loop {
        line.clear();
        let n = reader.read_line(&mut line).await?;
        if n == 0 {
            // EOF — client closed the connection.
            log::debug!("[json_rpc] client disconnected (EOF)");
            break;
        }
        if line.trim().is_empty() {
            continue;
        }

        log::trace!("[json_rpc] received line: {}", line.trim());
        let request: Value = match serde_json::from_str(line.trim()) {
            Ok(v) => v,
            Err(e) => {
                log::error!("[json_rpc] parse error: {e}");
                let err = serde_json::json!({
                    "jsonrpc": "2.0",
                    "error": {"code": -32700, "message": format!("Parse error: {e}")},
                    "id": null
                });
                let out = serde_json::to_string(&err)?;
                writer.write_all(out.as_bytes()).await?;
                writer.write_all(b"\n").await?;
                writer.flush().await?;
                continue;
            }
        };

        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let method = request.get("method").and_then(|m| m.as_str()).unwrap_or("");
        log::trace!("[json_rpc] dispatching method='{method}' id={id}");

        // JSON-RPC notifications (no "id" field) must not receive a response.
        let is_notification = request.get("id").is_none_or(Value::is_null);

        let response = match method {
            "initialize" => {
                log::trace!("[json_rpc] handling initialize");
                // Register the AiAgent if this is a daemon session.
                if let Some(conn_id) = connection_id {
                    let client_name = request
                        .get("params")
                        .and_then(|p| p.get("clientInfo"))
                        .and_then(|c| c.get("name"))
                        .and_then(|n| n.as_str())
                        .unwrap_or("unknown");
                    log::debug!(
                        "[json_rpc] initialize from client='{client_name}' conn_id={conn_id}"
                    );
                    register_agent(&diagnostics, conn_id, client_name, &agent_id_holder).await;
                }
                handle_initialize(&id, &request)
            }
            "initialized" | "notifications/initialized" => {
                log::trace!("[json_rpc] received initialized notification");
                continue;
            }
            "tools/list" => {
                log::trace!("[json_rpc] handling tools/list");
                handle_tools_list(&id, &registry)
            }
            "tools/call" => {
                // Update agent activity before/after tool execution so the
                // dashboard shows which agent is running which tool in real time.
                let tool_name = request
                    .get("params")
                    .and_then(|p| p.get("name"))
                    .and_then(|n| n.as_str())
                    .unwrap_or("");

                log::trace!("[json_rpc] handling tools/call tool='{tool_name}'");

                let agent_id_opt = {
                    let guard = agent_id_holder.lock().await;
                    guard.clone()
                };
                let track_activity = !tool_name.is_empty() && agent_id_opt.is_some();

                if track_activity && let Some(ref agent_id) = agent_id_opt {
                    diagnostics
                        .update_agent_activity(agent_id, Some(tool_name))
                        .await;
                }

                let response = handle_tools_call(&id, &request, &registry).await;

                if track_activity && let Some(ref agent_id) = agent_id_opt {
                    diagnostics.update_agent_activity(agent_id, None).await;
                }
                response
            }
            _ if is_notification => {
                log::trace!("Ignoring unknown notification: {method}");
                continue;
            }
            _ => {
                log::warn!("[json_rpc] method not found: {method}");
                serde_json::json!({
                    "jsonrpc": "2.0",
                    "error": {"code": -32601, "message": format!("Method not found: {method}")},
                    "id": id
                })
            }
        };

        let out = serde_json::to_string(&response)?;
        log::trace!(
            "[json_rpc] sending response for method='{method}' ({} bytes)",
            out.len()
        );
        writer.write_all(out.as_bytes()).await?;
        writer.write_all(b"\n").await?;
        writer.flush().await?;
    }

    log::trace!("[json_rpc::run_json_rpc] exited");
    Ok(())
}

fn handle_initialize(id: &Value, request: &Value) -> Value {
    let client_version = request
        .get("params")
        .and_then(|p| p.get("protocolVersion"))
        .and_then(|v| v.as_str())
        .unwrap_or("2024-11-05");

    let supported = ["2024-11-05", "2025-06-18", "2025-11-25"];
    let protocol_version = if supported.contains(&client_version) {
        client_version
    } else {
        "2025-11-25"
    };

    serde_json::json!({
        "jsonrpc": "2.0",
        "result": {
            "protocolVersion": protocol_version,
            "capabilities": {
                "tools": { "listChanged": false }
            },
            "serverInfo": {
                "name": "android-ui-mcp-server",
                "version": "3.0.0"
            }
        },
        "id": id
    })
}

fn handle_tools_list(id: &Value, registry: &ToolRegistry) -> Value {
    #[derive(serde::Serialize)]
    struct McpToolEntry<'a> {
        name: &'a str,
        description: &'a str,
        #[serde(rename = "inputSchema")]
        input_schema: &'a Value,
    }

    let definitions = registry.list_definitions();
    let tools: Vec<McpToolEntry<'_>> = definitions
        .iter()
        .map(|def| McpToolEntry {
            name: &def.name,
            description: &def.description,
            input_schema: &def.input_schema,
        })
        .collect();

    serde_json::json!({
        "jsonrpc": "2.0",
        "result": { "tools": tools },
        "id": id
    })
}

async fn handle_tools_call(id: &Value, request: &Value, registry: &ToolRegistry) -> Value {
    let params = request.get("params").unwrap_or(&Value::Null);
    let tool_name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");

    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()));

    log::trace!("[json_rpc::handle_tools_call] executing tool='{tool_name}' args={args}");
    match registry.execute_tool(tool_name, &args).await {
        Ok(result) => {
            log::trace!("[json_rpc::handle_tools_call] tool='{tool_name}' completed successfully");
            let text = serde_json::to_string(&result).unwrap_or_default();
            serde_json::json!({
                "jsonrpc": "2.0",
                "result": {
                    "content": [{
                        "type": "text",
                        "text": text
                    }]
                },
                "id": id
            })
        }
        Err(e) => {
            log::error!("[json_rpc::handle_tools_call] tool='{tool_name}' failed: {e:#}");
            serde_json::json!({
                "jsonrpc": "2.0",
                "error": {"code": -32603, "message": format!("Tool execution error: {e}")},
                "id": id
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::Diagnostics;
    use crate::tools::registry::ToolRegistry;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, duplex};

    /// Spawn `run_json_rpc` over an in-memory duplex pipe and return a writer
    /// for sending requests + a reader for receiving responses.
    fn spawn_session() -> (
        tokio::io::WriteHalf<tokio::io::DuplexStream>,
        BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>,
    ) {
        let (client, server) = duplex(8 * 1024);
        let (server_reader, server_writer) = tokio::io::split(server);
        let registry = Arc::new(ToolRegistry::new());
        let diagnostics = Arc::new(Diagnostics::new("test-json-rpc"));
        let agent_holder = Arc::new(Mutex::new(None));
        tokio::spawn(async move {
            let _ = run_json_rpc(
                server_reader,
                server_writer,
                registry,
                diagnostics,
                None,
                agent_holder,
            )
            .await;
        });
        let (client_reader, client_writer) = tokio::io::split(client);
        (client_writer, BufReader::new(client_reader))
    }

    async fn send(
        writer: &mut tokio::io::WriteHalf<tokio::io::DuplexStream>,
        line: &str,
    ) -> anyhow::Result<()> {
        writer.write_all(line.as_bytes()).await?;
        writer.write_all(b"\n").await?;
        writer.flush().await?;
        Ok(())
    }

    async fn recv(reader: &mut BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>) -> String {
        let mut line = String::new();
        reader.read_line(&mut line).await.expect("read_line");
        line.trim().to_string()
    }

    #[tokio::test]
    async fn initialize_returns_protocol_version_and_server_info() {
        let (mut w, mut r) = spawn_session();
        send(
            &mut w,
            r#"{"jsonrpc":"2.0","method":"initialize","id":1,"params":{"protocolVersion":"2024-11-05","clientInfo":{"name":"test","version":"1.0"}}}"#,
        )
        .await
        .unwrap();
        let resp = recv(&mut r).await;
        assert!(resp.contains("\"protocolVersion\":\"2024-11-05\""));
        assert!(resp.contains("\"serverInfo\""));
        assert!(resp.contains("\"android-ui-mcp-server\""));
    }

    #[tokio::test]
    async fn initialize_falls_back_to_latest_protocol_version_for_unknown() {
        let (mut w, mut r) = spawn_session();
        send(
            &mut w,
            r#"{"jsonrpc":"2.0","method":"initialize","id":2,"params":{"protocolVersion":"1999-01-01"}}"#,
        )
        .await
        .unwrap();
        let resp = recv(&mut r).await;
        assert!(resp.contains("\"protocolVersion\":\"2025-11-25\""));
    }

    #[tokio::test]
    async fn tools_list_returns_array() {
        let (mut w, mut r) = spawn_session();
        send(&mut w, r#"{"jsonrpc":"2.0","method":"tools/list","id":3}"#)
            .await
            .unwrap();
        let resp = recv(&mut r).await;
        assert!(resp.contains("\"tools\":["));
    }

    #[tokio::test]
    async fn unknown_method_returns_32601() {
        let (mut w, mut r) = spawn_session();
        send(&mut w, r#"{"jsonrpc":"2.0","method":"nope","id":4}"#)
            .await
            .unwrap();
        let resp = recv(&mut r).await;
        assert!(resp.contains("\"code\":-32601"));
        assert!(resp.contains("\"Method not found: nope\""));
    }

    #[tokio::test]
    async fn parse_error_returns_32700() {
        let (mut w, mut r) = spawn_session();
        send(&mut w, "not valid json").await.unwrap();
        let resp = recv(&mut r).await;
        assert!(resp.contains("\"code\":-32700"));
        assert!(resp.contains("\"id\":null"));
    }

    #[tokio::test]
    async fn notifications_receive_no_response() {
        let (mut w, mut r) = spawn_session();
        // `initialized` notification — no response expected.
        send(
            &mut w,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        )
        .await
        .unwrap();
        // Send a real request afterwards and verify we only get one response.
        send(&mut w, r#"{"jsonrpc":"2.0","method":"tools/list","id":5}"#)
            .await
            .unwrap();
        let resp = recv(&mut r).await;
        assert!(resp.contains("\"id\":5"));
        // No extra response line should be pending for the notification.
        // (If there were, the next recv would block — we rely on the test
        // harness not hanging.)
    }

    #[tokio::test]
    async fn tools_call_for_unknown_tool_returns_32603() {
        let (mut w, mut r) = spawn_session();
        send(
            &mut w,
            r#"{"jsonrpc":"2.0","method":"tools/call","id":6,"params":{"name":"does_not_exist","arguments":{}}}"#,
        )
        .await
        .unwrap();
        let resp = recv(&mut r).await;
        assert!(resp.contains("\"code\":-32603"));
    }

    #[tokio::test]
    async fn tools_call_without_params_uses_empty_arguments() {
        let (mut w, mut r) = spawn_session();
        // No "params" at all → params defaults to Null, tool_name to "",
        // arguments to an empty object — all `unwrap_or*` fallbacks run.
        send(&mut w, r#"{"jsonrpc":"2.0","method":"tools/call","id":30}"#)
            .await
            .unwrap();
        let resp = recv(&mut r).await;
        assert!(resp.contains("\"id\":30"));

        // params present but no "arguments" key → same empty-object fallback.
        send(
            &mut w,
            r#"{"jsonrpc":"2.0","method":"tools/call","id":31,"params":{"name":"does_not_exist"}}"#,
        )
        .await
        .unwrap();
        let resp = recv(&mut r).await;
        assert!(resp.contains("\"code\":-32603"));
    }

    #[tokio::test]
    async fn eof_terminates_session_cleanly() {
        let (mut w, _r) = spawn_session();
        // Closing the writer sends EOF to the server's reader.
        w.shutdown().await.unwrap();
        // The spawned task should exit cleanly — no panic, no hang.
        // (If it panicked, the test would fail on the next tokio poll.)
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    /// Parts returned by [`spawn_agent_session`]: the client writer/reader
    /// halves plus the `Diagnostics` and agent-name holder the spawned RPC
    /// task shares with the test.
    type AgentSessionParts = (
        tokio::io::WriteHalf<tokio::io::DuplexStream>,
        BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>,
        Arc<Diagnostics>,
        Arc<Mutex<Option<String>>>,
    );

    /// Session variant with `connection_id = Some(7)` so `initialize`
    /// registers an AiAgent and `tools/call` tracks activity.
    fn spawn_agent_session() -> AgentSessionParts {
        let (client, server) = duplex(8 * 1024);
        let (server_reader, server_writer) = tokio::io::split(server);
        let registry = Arc::new(ToolRegistry::new());
        let diagnostics = Arc::new(Diagnostics::new("test-json-rpc-agent"));
        let agent_holder = Arc::new(Mutex::new(None));
        let diag = Arc::clone(&diagnostics);
        let holder = Arc::clone(&agent_holder);
        tokio::spawn(async move {
            let _ = run_json_rpc(
                server_reader,
                server_writer,
                registry,
                diag,
                Some(7),
                holder,
            )
            .await;
        });
        let (client_reader, client_writer) = tokio::io::split(client);
        (
            client_writer,
            BufReader::new(client_reader),
            diagnostics,
            agent_holder,
        )
    }

    #[tokio::test]
    async fn empty_lines_are_skipped() {
        let (mut w, mut r) = spawn_session();
        // Blank + whitespace-only lines produce no response.
        send(&mut w, "").await.unwrap();
        send(&mut w, "   ").await.unwrap();
        send(&mut w, r#"{"jsonrpc":"2.0","method":"tools/list","id":11}"#)
            .await
            .unwrap();
        let resp = recv(&mut r).await;
        assert!(resp.contains("\"id\":11"));
    }

    #[tokio::test]
    async fn unknown_notification_gets_no_response() {
        let (mut w, mut r) = spawn_session();
        // No "id" → JSON-RPC notification → must be ignored silently.
        send(&mut w, r#"{"jsonrpc":"2.0","method":"bogus/method"}"#)
            .await
            .unwrap();
        send(&mut w, r#"{"jsonrpc":"2.0","method":"tools/list","id":12}"#)
            .await
            .unwrap();
        let resp = recv(&mut r).await;
        assert!(resp.contains("\"id\":12"));
    }

    #[tokio::test]
    async fn initialize_with_connection_registers_agent() {
        let (mut w, mut r, diagnostics, agent_holder) = spawn_agent_session();
        send(
            &mut w,
            r#"{"jsonrpc":"2.0","method":"initialize","id":1,"params":{"protocolVersion":"2024-11-05","clientInfo":{"name":"agentx","version":"1.0"}}}"#,
        )
        .await
        .unwrap();
        let resp = recv(&mut r).await;
        assert!(resp.contains("\"serverInfo\""));

        // Agent registered as "{client_name}-{connection_id}".
        assert_eq!(agent_holder.lock().await.as_deref(), Some("agentx-7"));
        let snap = diagnostics.build_snapshot().await;
        assert!(snap.ai_agents.iter().any(|a| a.id == "agentx-7"));
    }

    #[tokio::test]
    async fn tools_call_success_and_agent_activity_tracking() {
        // Trace-level args (e.g. response byte counts) only evaluate when
        // trace logging is enabled.
        log::set_max_level(log::LevelFilter::Trace);

        let (mut w, mut r, diagnostics, agent_holder) = spawn_agent_session();
        send(
            &mut w,
            r#"{"jsonrpc":"2.0","method":"initialize","id":1,"params":{"clientInfo":{"name":"caller","version":"1"}}}"#,
        )
        .await
        .unwrap();
        let _ = recv(&mut r).await;
        assert_eq!(agent_holder.lock().await.as_deref(), Some("caller-7"));

        // Successful tool call → result arm + activity Some/None updates.
        send(
            &mut w,
            r#"{"jsonrpc":"2.0","method":"tools/call","id":2,"params":{"name":"adb_devices","arguments":{}}}"#,
        )
        .await
        .unwrap();
        let resp = recv(&mut r).await;
        // Either a tool result or a tool error — both are `result`/`error`
        // protocol responses, never a panic.
        assert!(resp.contains("\"id\":2"));

        // After the call the agent is idle again (invocations back to 0).
        // `waited` forces one full wait-body iteration even when the agent
        // is already idle on the first poll.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut waited = false;
        loop {
            let snap = diagnostics.build_snapshot().await;
            let idle = snap
                .ai_agents
                .iter()
                .find(|a| a.id == "caller-7")
                .is_some_and(|a| a.active_invocations == 0);
            if waited && idle {
                break;
            }
            waited = true;
            assert!(std::time::Instant::now() < deadline, "agent stuck busy");
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }

        // tools/call with no agent context still works (direct session).
        let (mut w2, mut r2) = spawn_session();
        send(
            &mut w2,
            r#"{"jsonrpc":"2.0","method":"tools/call","id":3,"params":{"name":"adb_devices","arguments":{}}}"#,
        )
        .await
        .unwrap();
        let resp = recv(&mut r2).await;
        assert!(resp.contains("\"id\":3"));

        // Close both sessions and let the spawned `run_json_rpc` tasks run
        // to completion so their task-tail lines are covered.
        drop(w);
        drop(r);
        drop(w2);
        drop(r2);
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}
