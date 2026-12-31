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
use crate::diagnostics::{Diagnostics, ToolInvocationOutcome};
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
    W: AsyncWrite + Unpin + Send + 'static,
{
    use tokio::io::{AsyncBufReadExt, BufReader};

    let mut reader = BufReader::new(reader);
    // Shared writer — every response (inline or produced by a spawned
    // tools/call task) is written atomically under this mutex so lines never
    // interleave. Responses may complete out of order; JSON-RPC clients
    // match them by `id`.
    let writer = Arc::new(Mutex::new(writer));
    let mut line = String::new();
    // In-flight tools/call tasks keyed by the JSON-serialized request id.
    // Used for `notifications/cancelled` and aborted wholesale when the
    // session ends.
    let mut in_flight: std::collections::HashMap<String, InFlightCall> =
        std::collections::HashMap::new();
    log::trace!("[json_rpc::run_json_rpc] entered, conn_id={connection_id:?}");

    let result = loop {
        line.clear();
        let n = match reader.read_line(&mut line).await {
            Ok(n) => n,
            Err(e) => break Err(e.into()),
        };
        if n == 0 {
            // EOF — client closed the connection.
            log::debug!("[json_rpc] client disconnected (EOF)");
            break Ok(());
        }
        // Reap completed call tasks so the map does not grow unbounded.
        in_flight.retain(|_, call| !call.handle.is_finished());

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
                if let Err(e) = write_response_line(&writer, &err).await {
                    break Err(e);
                }
                continue;
            }
        };

        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let method = request
            .get("method")
            .and_then(|m| m.as_str())
            .unwrap_or("")
            .to_string();
        log::trace!("[json_rpc] dispatching method='{method}' id={id}");

        // JSON-RPC notifications (no "id" field) must not receive a response.
        let is_notification = request.get("id").is_none_or(Value::is_null);

        match method.as_str() {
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
                let response = handle_initialize(&id, &request);
                if let Err(e) = write_response_line(&writer, &response).await {
                    break Err(e);
                }
            }
            "initialized" | "notifications/initialized" => {
                log::trace!("[json_rpc] received initialized notification");
            }
            "notifications/cancelled" => {
                // MCP cancellation: abort the in-flight call task (if still
                // running) and close out its tracking state so neither the
                // dashboard nor the history leaks a forever-active entry.
                let request_id = request.get("params").and_then(|p| p.get("requestId"));
                if let Some(request_id) = request_id {
                    let key = serde_json::to_string(request_id).unwrap_or_default();
                    if let Some(call) = in_flight.remove(&key) {
                        log::info!("[json_rpc] cancelling in-flight tools/call id={request_id}");
                        call.abort_and_finish(&diagnostics).await;
                    } else {
                        log::trace!(
                            "[json_rpc] cancellation for unknown/completed id={request_id}"
                        );
                    }
                }
            }
            "tools/list" => {
                log::trace!("[json_rpc] handling tools/list");
                let response = handle_tools_list(&id, &registry);
                if let Err(e) = write_response_line(&writer, &response).await {
                    break Err(e);
                }
            }
            "tools/call" => {
                // Tool calls run in their own tasks: the read loop keeps
                // processing further requests immediately. This is load-bearing —
                // a stalled tool (e.g. a hanging device interaction) must never
                // freeze the whole session, and `notifications/cancelled` can
                // only be read while the loop is not blocked. State-mutating
                // tools are serialized per-device inside the registry, so
                // concurrent dispatch is safe.
                let tool_name = request
                    .get("params")
                    .and_then(|p| p.get("name"))
                    .and_then(|n| n.as_str())
                    .unwrap_or("")
                    .to_string();

                log::trace!("[json_rpc] spawning tools/call task tool='{tool_name}'");

                let agent_id_opt = {
                    let guard = agent_id_holder.lock().await;
                    guard.clone()
                };
                let request_args = request
                    .get("params")
                    .and_then(|p| p.get("arguments"))
                    .cloned()
                    .unwrap_or_else(|| Value::Object(serde_json::Map::new()));

                if let Some(ref agent_id) = agent_id_opt
                    && !tool_name.is_empty()
                {
                    diagnostics
                        .update_agent_activity(agent_id, Some(&tool_name))
                        .await;
                }

                let invocation_id = if tool_name.is_empty() {
                    None
                } else {
                    let description = registry
                        .definition(&tool_name)
                        .map(|definition| definition.description.clone())
                        .unwrap_or_default();
                    Some(
                        diagnostics
                            .begin_tool_invocation(
                                &tool_name,
                                &description,
                                agent_id_opt.as_deref(),
                                &request_args,
                            )
                            .await,
                    )
                };

                let task_registry = Arc::clone(&registry);
                let task_diagnostics = Arc::clone(&diagnostics);
                let task_writer = Arc::clone(&writer);
                let task_id = id.clone();
                let task_tool = tool_name.clone();
                let task_agent = agent_id_opt.clone();
                let handle = tokio::spawn(async move {
                    let response =
                        handle_tools_call(&task_id, &task_tool, &request_args, &task_registry)
                            .await;

                    if let Some(invocation_id) = invocation_id {
                        let (success, payload) = tool_history_payload(&response);
                        let outcome = if success {
                            ToolInvocationOutcome::Success(payload)
                        } else {
                            ToolInvocationOutcome::Failure(payload)
                        };
                        task_diagnostics
                            .finish_tool_invocation(invocation_id, outcome)
                            .await;
                    }

                    if let Some(ref agent_id) = task_agent
                        && !task_tool.is_empty()
                    {
                        task_diagnostics.update_agent_activity(agent_id, None).await;
                    }

                    if let Err(e) = write_response_line(&task_writer, &response).await {
                        log::warn!("[json_rpc] tools/call response write failed: {e:#}");
                    }
                });

                if !is_notification {
                    let key = serde_json::to_string(&id).unwrap_or_default();
                    in_flight.insert(
                        key,
                        InFlightCall {
                            handle,
                            tool_name,
                            invocation_id,
                            agent_id: agent_id_opt,
                        },
                    );
                }
            }
            _ if is_notification => {
                log::trace!("Ignoring unknown notification: {method}");
            }
            _ => {
                log::warn!("[json_rpc] method not found: {method}");
                let response = serde_json::json!({
                    "jsonrpc": "2.0",
                    "error": {"code": -32601, "message": format!("Method not found: {method}")},
                    "id": id
                });
                if let Err(e) = write_response_line(&writer, &response).await {
                    break Err(e);
                }
            }
        }
    };

    // The session is ending — abort any in-flight tool calls; the client is
    // gone, so their responses have nowhere to go. Their invocation entries
    // are closed out as failures so the dashboard does not leak active rows.
    for (_, call) in in_flight {
        call.abort_and_finish(&diagnostics).await;
    }

    log::trace!("[json_rpc::run_json_rpc] exited");
    result
}

/// A spawned `tools/call` task plus the metadata needed to close out its
/// tracking state when it is cancelled or the session ends mid-flight.
struct InFlightCall {
    handle: tokio::task::JoinHandle<()>,
    tool_name: String,
    invocation_id: Option<u64>,
    agent_id: Option<String>,
}

impl InFlightCall {
    /// Abort the task if still running and close out the tracking state:
    /// without this the invocation would stay "active" in `Diagnostics`
    /// forever, because the aborted task never reaches its own completion
    /// bookkeeping.
    async fn abort_and_finish(self, diagnostics: &Arc<Diagnostics>) {
        if self.handle.is_finished() {
            return;
        }
        log::info!(
            "[json_rpc] aborting in-flight tools/call tool='{}'",
            self.tool_name
        );
        self.handle.abort();
        // Wait for the abort to take effect so the bookkeeping below cannot
        // race the task's own completion path.
        let _ = self.handle.await;
        if let Some(invocation_id) = self.invocation_id {
            diagnostics
                .finish_tool_invocation(
                    invocation_id,
                    ToolInvocationOutcome::Failure(serde_json::json!({
                        "error": "cancelled",
                        "success": false,
                    })),
                )
                .await;
        }
        if let Some(agent_id) = self.agent_id {
            diagnostics.update_agent_activity(&agent_id, None).await;
        }
    }
}

/// Serialize one JSON-RPC response and write it as a single line under the
/// writer mutex.
async fn write_response_line<W>(writer: &Arc<Mutex<W>>, response: &Value) -> anyhow::Result<()>
where
    W: AsyncWrite + Unpin,
{
    use tokio::io::AsyncWriteExt;
    let out = serde_json::to_string(response)?;
    log::trace!("[json_rpc] sending response ({} bytes)", out.len());
    let mut guard = writer.lock().await;
    guard.write_all(out.as_bytes()).await?;
    guard.write_all(b"\n").await?;
    guard.flush().await?;
    drop(guard);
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

/// Extract a history payload and success state from a JSON-RPC response.
/// Tool-level failures are MCP results whose serialized `ToolResult` contains
/// `success:false`; protocol failures use the JSON-RPC `error` object instead.
fn tool_history_payload(response: &Value) -> (bool, Value) {
    if let Some(error) = response.get("error") {
        return (false, error.clone());
    }
    let Some(text) = response
        .get("result")
        .and_then(|result| result.get("content"))
        .and_then(Value::as_array)
        .and_then(|content| content.first())
        .and_then(|item| item.get("text"))
        .and_then(Value::as_str)
    else {
        return (
            false,
            serde_json::json!({ "error": "malformed tools/call response" }),
        );
    };
    match serde_json::from_str::<Value>(text) {
        Ok(payload) => {
            let success = payload
                .get("success")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            (success, payload)
        }
        Err(error) => (
            false,
            serde_json::json!({
                "error": format!("unparseable tool result: {error}"),
                "raw": text,
            }),
        ),
    }
}

async fn handle_tools_call(
    id: &Value,
    tool_name: &str,
    args: &Value,
    registry: &ToolRegistry,
) -> Value {
    log::trace!("[json_rpc::handle_tools_call] executing tool='{tool_name}' args={args}");
    match registry.execute_tool(tool_name, args).await {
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
        spawn_session_with_registry(ToolRegistry::new()).0
    }

    type SessionEnds = (
        tokio::io::WriteHalf<tokio::io::DuplexStream>,
        BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>,
    );

    /// `spawn_session` with a caller-provided registry — tests can register
    /// fake tools with controlled timing. Returns the session ends plus the
    /// diagnostics handle so assertions can inspect invocation history.
    fn spawn_session_with_registry(registry: ToolRegistry) -> (SessionEnds, Arc<Diagnostics>) {
        let (client, server) = duplex(64 * 1024);
        let (server_reader, server_writer) = tokio::io::split(server);
        let registry = Arc::new(registry);
        let diagnostics = Arc::new(Diagnostics::new("test-json-rpc"));
        let diagnostics_ret = Arc::clone(&diagnostics);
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
        (
            (client_writer, BufReader::new(client_reader)),
            diagnostics_ret,
        )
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
        spawn_agent_session_with_registry(ToolRegistry::new())
    }

    fn spawn_agent_session_with_registry(registry: ToolRegistry) -> AgentSessionParts {
        let (client, server) = duplex(8 * 1024);
        let (server_reader, server_writer) = tokio::io::split(server);
        let registry = Arc::new(registry);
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

    /// Deterministic successful tool used by the tracking integration test —
    /// real `adb_*` tools depend on the host adb server and cannot prove the
    /// success path in CI.
    struct AlwaysOkTool;

    #[async_trait::async_trait]
    impl crate::tools::McpTool for AlwaysOkTool {
        fn name(&self) -> &'static str {
            "test_always_ok"
        }

        fn description(&self) -> &'static str {
            "Always succeeds"
        }

        fn input_schema(&self) -> Value {
            serde_json::json!({"type": "object"})
        }

        async fn execute(&self, args: &Value) -> crate::tools::ToolResult {
            let mut data = serde_json::Map::new();
            data.insert("echo".to_string(), args.clone());
            crate::tools::ToolResult::ok(data)
        }
    }

    #[tokio::test]
    async fn tools_call_success_and_agent_activity_tracking() {
        // Trace-level args (e.g. response byte counts) only evaluate when
        // trace logging is enabled.
        log::set_max_level(log::LevelFilter::Trace);

        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(AlwaysOkTool));
        let (mut w, mut r, diagnostics, agent_holder) = spawn_agent_session_with_registry(registry);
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
            r#"{"jsonrpc":"2.0","method":"tools/call","id":2,"params":{"name":"test_always_ok","arguments":{"probe":true}}}"#,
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

        // The completed invocation is visible both in the per-tool expandable
        // history and in the global Tool Calls History snapshot feed.
        let snap = diagnostics.build_snapshot().await;
        let tool = snap
            .active_tools
            .iter()
            .find(|tool| tool.name == "test_always_ok")
            .expect("test_always_ok tracked in active tools");
        assert!(!tool.in_use);
        assert_eq!(tool.active_invocations, 0);
        let history = tool
            .invocation_history
            .as_ref()
            .expect("per-tool invocation history");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0]["agentId"], "caller-7");
        assert!(history[0].get("requestArgs").is_some());
        assert_eq!(history[0]["success"], true);
        assert_eq!(history[0]["result"]["echo"]["probe"], true);
        let progress = snap
            .tool_progress
            .iter()
            .find(|entry| entry.tool_name == "test_always_ok")
            .expect("global tool progress entry");
        assert_eq!(progress.stage, "completed");
        assert!(progress.completed_at.is_some());
        assert!(progress.request_args.is_some());
        assert!(progress.response_result.is_some());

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

    #[test]
    fn tool_history_payload_handles_result_error_and_malformed_responses() {
        let success_response = serde_json::json!({
            "result": {"content": [{"type": "text", "text": "{\"success\":true,\"value\":1}"}]}
        });
        let (success, payload) = tool_history_payload(&success_response);
        assert!(success);
        assert_eq!(payload["value"], 1);

        let tool_failure_response = serde_json::json!({
            "result": {"content": [{"type": "text", "text": "{\"success\":false,\"error\":\"boom\"}"}]}
        });
        let (success, payload) = tool_history_payload(&tool_failure_response);
        assert!(!success);
        assert_eq!(payload["error"], "boom");

        let protocol_error = serde_json::json!({
            "error": {"code": -32602, "message": "Unknown tool"}
        });
        let (success, payload) = tool_history_payload(&protocol_error);
        assert!(!success);
        assert_eq!(payload["message"], "Unknown tool");

        let malformed = serde_json::json!({"result": {"content": []}});
        let (success, payload) = tool_history_payload(&malformed);
        assert!(!success);
        assert_eq!(payload["error"], "malformed tools/call response");

        let unparseable = serde_json::json!({
            "result": {"content": [{"type": "text", "text": "not-json"}]}
        });
        let (success, payload) = tool_history_payload(&unparseable);
        assert!(!success);
        assert_eq!(payload["raw"], "not-json");
        assert!(
            payload["error"]
                .as_str()
                .is_some_and(|message| message.starts_with("unparseable tool result:"))
        );
    }

    /// Tool that blocks until released — proves that one stuck call cannot
    /// freeze the session. `started` fires once execution begins so the test
    /// can sequence requests deterministically.
    struct BlockingTool {
        started: Arc<tokio::sync::Notify>,
        release: Arc<tokio::sync::Notify>,
    }

    #[async_trait::async_trait]
    impl crate::tools::McpTool for BlockingTool {
        fn name(&self) -> &'static str {
            "test_blocking"
        }

        fn description(&self) -> &'static str {
            "Blocks until released by the test"
        }

        fn input_schema(&self) -> Value {
            serde_json::json!({"type": "object"})
        }

        async fn execute(&self, _args: &Value) -> crate::tools::ToolResult {
            self.started.notify_one();
            self.release.notified().await;
            let mut data = serde_json::Map::new();
            data.insert("released".to_string(), serde_json::json!(true));
            crate::tools::ToolResult::ok(data)
        }
    }

    fn blocking_registry() -> (
        ToolRegistry,
        Arc<tokio::sync::Notify>,
        Arc<tokio::sync::Notify>,
    ) {
        let started = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(BlockingTool {
            started: Arc::clone(&started),
            release: Arc::clone(&release),
        }));
        (registry, started, release)
    }

    #[tokio::test]
    async fn slow_tool_does_not_block_other_requests() {
        // Regression test for the production wedge: the serial loop would
        // wait for a stuck tools/call before even reading the next request,
        // so one hanging tool froze the entire MCP session forever.
        let (registry, started, release) = blocking_registry();
        let ((mut w, mut r), _diagnostics) = spawn_session_with_registry(registry);

        send(
            &mut w,
            r#"{"jsonrpc":"2.0","method":"tools/call","id":20,"params":{"name":"test_blocking","arguments":{}}}"#,
        )
        .await
        .unwrap();
        // Wait until the blocking tool is actually executing.
        tokio::time::timeout(std::time::Duration::from_secs(2), started.notified())
            .await
            .expect("blocking tool did not start");

        // While it is stuck, a second request must still be answered.
        send(&mut w, r#"{"jsonrpc":"2.0","method":"tools/list","id":21}"#)
            .await
            .unwrap();
        let first = tokio::time::timeout(std::time::Duration::from_secs(2), recv(&mut r))
            .await
            .expect("tools/list was blocked by the in-flight tool call");
        assert!(
            first.contains("\"id\":21"),
            "unexpected first response: {first}"
        );

        // Releasing the blocked tool produces its response afterwards.
        release.notify_one();
        let second = tokio::time::timeout(std::time::Duration::from_secs(2), recv(&mut r))
            .await
            .expect("blocking tool response missing after release");
        assert!(
            second.contains("\"id\":20"),
            "unexpected second response: {second}"
        );
    }

    #[tokio::test]
    async fn cancelled_call_is_aborted_and_session_survives() {
        let (registry, started, _release) = blocking_registry();
        let ((mut w, mut r), _diagnostics) = spawn_session_with_registry(registry);

        send(
            &mut w,
            r#"{"jsonrpc":"2.0","method":"tools/call","id":30,"params":{"name":"test_blocking","arguments":{}}}"#,
        )
        .await
        .unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(2), started.notified())
            .await
            .expect("blocking tool did not start");

        // Cancel the in-flight call, then prove the session still answers.
        send(
            &mut w,
            r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":30}}"#,
        )
        .await
        .unwrap();
        send(&mut w, r#"{"jsonrpc":"2.0","method":"tools/list","id":31}"#)
            .await
            .unwrap();
        let resp = tokio::time::timeout(std::time::Duration::from_secs(2), recv(&mut r))
            .await
            .expect("session wedged after cancellation");
        assert!(resp.contains("\"id\":31"), "unexpected response: {resp}");

        // The aborted call must not produce a late response.
        let late = tokio::time::timeout(std::time::Duration::from_millis(400), recv(&mut r)).await;
        assert!(
            late.is_err() || !late.as_ref().is_ok_and(|line| line.contains("\"id\":30")),
            "cancelled call produced a response: {late:?}"
        );
    }
}
