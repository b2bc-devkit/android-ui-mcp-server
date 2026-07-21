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

    loop {
        line.clear();
        let n = reader.read_line(&mut line).await?;
        if n == 0 {
            // EOF — client closed the connection.
            break;
        }
        if line.trim().is_empty() {
            continue;
        }

        let request: Value = match serde_json::from_str(line.trim()) {
            Ok(v) => v,
            Err(e) => {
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

        // JSON-RPC notifications (no "id" field) must not receive a response.
        let is_notification =
            request.get("id").is_none() || request.get("id").is_some_and(Value::is_null);

        let response = match method {
            "initialize" => {
                // Register the AiAgent if this is a daemon session.
                if let Some(conn_id) = connection_id {
                    let client_name = request
                        .get("params")
                        .and_then(|p| p.get("clientInfo"))
                        .and_then(|c| c.get("name"))
                        .and_then(|n| n.as_str())
                        .unwrap_or("unknown");
                    register_agent(&diagnostics, conn_id, client_name, &agent_id_holder).await;
                }
                handle_initialize(&id, &request)
            }
            "initialized" | "notifications/initialized" => continue,
            "tools/list" => handle_tools_list(&id, &registry),
            "tools/call" => {
                // Update agent activity before/after tool execution so the
                // dashboard shows which agent is running which tool in real time.
                let tool_name = request
                    .get("params")
                    .and_then(|p| p.get("name"))
                    .and_then(|n| n.as_str())
                    .unwrap_or("");

                let agent_id_opt = {
                    let guard = agent_id_holder.lock().await;
                    guard.clone()
                };
                let track_activity = !tool_name.is_empty() && agent_id_opt.is_some();

                if track_activity {
                    if let Some(ref agent_id) = agent_id_opt {
                        diagnostics
                            .update_agent_activity(agent_id, Some(tool_name))
                            .await;
                    }
                }

                let response = handle_tools_call(&id, &request, &registry).await;

                if track_activity {
                    if let Some(ref agent_id) = agent_id_opt {
                        diagnostics.update_agent_activity(agent_id, None).await;
                    }
                }
                response
            }
            _ if is_notification => {
                log::debug!("Ignoring unknown notification: {method}");
                continue;
            }
            _ => serde_json::json!({
                "jsonrpc": "2.0",
                "error": {"code": -32601, "message": format!("Method not found: {method}")},
                "id": id
            }),
        };

        let out = serde_json::to_string(&response)?;
        writer.write_all(out.as_bytes()).await?;
        writer.write_all(b"\n").await?;
        writer.flush().await?;
    }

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
    let tools: Vec<Value> = registry
        .list_definitions()
        .into_iter()
        .map(|def| {
            serde_json::json!({
                "name": def.name,
                "description": def.description,
                "inputSchema": def.input_schema,
            })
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

    match registry.execute_tool(tool_name, &args).await {
        Ok(result) => {
            let result_json = serde_json::to_value(&result).unwrap_or(Value::Null);
            serde_json::json!({
                "jsonrpc": "2.0",
                "result": {
                    "content": [{
                        "type": "text",
                        "text": serde_json::to_string_pretty(&result_json).unwrap_or_default()
                    }]
                },
                "id": id
            })
        }
        Err(e) => serde_json::json!({
            "jsonrpc": "2.0",
            "error": {"code": -32603, "message": format!("Tool execution error: {e}")},
            "id": id
        }),
    }
}
