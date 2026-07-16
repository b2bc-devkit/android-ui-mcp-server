//! MCP server entry point — coordinates stdio transport, HTTP server, and tool registry.

use crate::diagnostics::Diagnostics;
use crate::tools::registry::ToolRegistry;
use serde_json::Value;

/// Run the MCP server — starts the HTTP admin UI server and the stdio transport concurrently.
///
/// This is the primary entry point when spawned by an AI agent (Claude, Cursor, etc.).
/// The HTTP server runs in a background task (admin UI + WebSocket live preview),
/// while the stdio loop runs on the main task (MCP JSON-RPC protocol for AI agents).
///
/// If `ANDROID_MCP_DISABLE_HTTP` is set, the HTTP server is skipped (headless mode).
pub async fn run_server() -> anyhow::Result<()> {
    let diagnostics = Diagnostics::init_logger("android-ui-mcp-server");
    let registry = ToolRegistry::new();
    log::info!("Registered {} tools", registry.tool_count());

    // Start the HTTP admin UI server in a background task (unless disabled).
    // The HTTP server blocks forever (axum::serve), so it must run in a spawned
    // task to avoid blocking the stdio loop.
    let http_disabled = std::env::var_os("ANDROID_MCP_DISABLE_HTTP").is_some();
    if http_disabled {
        log::info!("HTTP admin UI server disabled (ANDROID_MCP_DISABLE_HTTP set)");
    } else {
        let http_port: Option<u16> = std::env::var("ANDROID_MCP_HTTP_PORT")
            .ok()
            .and_then(|p| p.parse().ok());

        log::info!("Starting HTTP admin UI server in background...");
        tokio::spawn(async move {
            if let Err(e) =
                crate::http::server::run_http_server(http_port, None, None, Some(diagnostics)).await
            {
                log::error!("HTTP server error: {e:#}");
                // Don't abort — the stdio MCP transport can still work without the admin UI.
            }
        });

        // Give the HTTP server a moment to bind and write the port file.
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }

    // Run the MCP stdio loop on the main task.
    // This blocks until the AI agent closes stdin (EOF).
    run_stdio_loop(registry).await
}

/// Minimal JSON-RPC 2.0 over stdio — handles `initialize`, `tools/list`, `tools/call`.
/// This will be replaced by rust-mcp-sdk's StdioTransport once fully integrated.
async fn run_stdio_loop(registry: ToolRegistry) -> anyhow::Result<()> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();

    let mut reader = BufReader::new(stdin);
    let mut stdout = stdout;

    log::info!("MCP stdio server ready, reading JSON-RPC messages...");

    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).await?;
        if n == 0 {
            // EOF — client closed stdin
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
                stdout.write_all(out.as_bytes()).await?;
                stdout.write_all(b"\n").await?;
                stdout.flush().await?;
                continue;
            }
        };

        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let method = request.get("method").and_then(|m| m.as_str()).unwrap_or("");

        // JSON-RPC notifications (no "id" field) must not receive a response.
        // Standard MCP notifications: notifications/initialized, notifications/cancelled,
        // notifications/progress, notifications/roots/list_changed.
        let is_notification =
            request.get("id").is_none() || request.get("id").is_some_and(Value::is_null);

        let response = match method {
            "initialize" => handle_initialize(&id, &request),
            "initialized" | "notifications/initialized" => continue, // notification — no response
            "tools/list" => handle_tools_list(&id, &registry),
            "tools/call" => handle_tools_call(&id, &request, &registry).await,
            _ if is_notification => {
                // Unknown notification — don't send a response (per JSON-RPC 2.0 spec)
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
        stdout.write_all(out.as_bytes()).await?;
        stdout.write_all(b"\n").await?;
        stdout.flush().await?;
    }

    Ok(())
}

fn handle_initialize(id: &Value, request: &Value) -> Value {
    // Echo back the client's requested protocol version if we support it,
    // otherwise respond with our latest supported version.
    // Supported versions: 2024-11-05 (stable), 2025-06-18, 2025-11-25 (latest)
    let client_version = request
        .get("params")
        .and_then(|p| p.get("protocolVersion"))
        .and_then(|v| v.as_str())
        .unwrap_or("2024-11-05");

    let supported = ["2024-11-05", "2025-06-18", "2025-11-25"];
    let protocol_version = if supported.contains(&client_version) {
        client_version
    } else {
        "2025-11-25" // latest we support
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

    // Tools call blocking ADB I/O (AdbManager::shell, std::fs, std::thread::sleep).
    // The multi-threaded tokio runtime (#[tokio::main]) has multiple worker threads,
    // so blocking calls in async fn stall one worker but don't freeze the server.
    // For production, each tool should use spawn_blocking internally.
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
