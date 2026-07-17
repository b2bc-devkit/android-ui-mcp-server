//! MCP server entry point — coordinates stdio transport, HTTP server, TCP
//! daemon listener, and tool registry.
//!
//! ## Daemon + shim architecture
//!
//! When `android-mcp-server` starts, `main.rs` checks if a daemon is already
//! running (via the MCP port file + TCP probe). If so, the process enters
//! *shim mode* (see `shim.rs`) and bridges stdio ↔ TCP. If not, the process
//! becomes the *daemon* by calling `run_server()`:
//!
//! 1. Starts the HTTP admin UI server in a background task (as before).
//! 2. Starts the TCP MCP listener in a background task (new — accepts shim
//!    connections from other AI clients).
//! 3. Runs the stdio JSON-RPC loop on the main task (for the first AI client
//!    — zero TCP overhead).
//!
//! The daemon owns all shared state: `ToolRegistry`, `Diagnostics`, ADB pool,
//! emulator cache. Each TCP session and the stdio session register as an
//! `AiAgent` in `Diagnostics`, so the admin dashboard sees all connected AI
//! clients in real time.

use crate::daemon::{DaemonLifecycle, run_mcp_tcp_listener};
use crate::diagnostics::Diagnostics;
use crate::tools::registry::ToolRegistry;
use serde_json::Value;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::Mutex;

/// Run the MCP daemon — starts HTTP admin UI, TCP MCP listener, and stdio
/// JSON-RPC loop concurrently.
///
/// This is the primary entry point when spawned by an AI agent (Claude, Cursor,
/// etc.) and no daemon is already running. The HTTP server and TCP listener
/// run in background tasks; the stdio loop runs on the main task and blocks
/// until the AI agent closes stdin (EOF).
///
/// If `ANDROID_MCP_DISABLE_HTTP` is set, the HTTP server is skipped (headless
/// mode). The TCP MCP listener always starts so other AI clients can connect
/// via shims.
pub async fn run_server() -> anyhow::Result<()> {
    let diagnostics = Diagnostics::init_logger("android-ui-mcp-server");
    let registry = Arc::new(ToolRegistry::new());
    log::info!("Registered {} tools", registry.tool_count());

    let lifecycle = DaemonLifecycle::new();

    // Start the HTTP admin UI server in a background task (unless disabled).
    let http_enabled = std::env::var_os("ANDROID_MCP_DISABLE_HTTP").is_none();
    if http_enabled {
        let http_port: Option<u16> = std::env::var("ANDROID_MCP_HTTP_PORT")
            .ok()
            .and_then(|p| p.parse().ok());

        log::info!("Starting HTTP admin UI server in background...");
        // The HTTP server creates its own SocketIo internally. Agent updates
        // go through Diagnostics which has its own emit mechanism (emit_snapshot).
        // Pass the shared ToolRegistry so per-serial mutexes work across REST
        // API and MCP tool calls.
        let diagnostics_for_http = diagnostics.clone();
        let registry_for_http = registry.clone();
        tokio::spawn(async move {
            if let Err(e) = crate::http::server::run_http_server_with_shutdown(
                http_port,
                None,
                None,
                Some(diagnostics_for_http),
                None,
                Some(registry_for_http),
            )
            .await
            {
                log::error!("HTTP server error: {e:#}");
            }
        });

        // Give the HTTP server a moment to bind and write the port file.
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    } else {
        log::info!("HTTP admin UI server disabled (ANDROID_MCP_DISABLE_HTTP set)");
    }

    // Start the TCP MCP listener in a background task (daemon mode).
    // This accepts connections from shim processes spawned by other AI clients.
    log::info!("Starting TCP MCP listener (daemon mode)...");
    let registry_for_tcp = registry.clone();
    let diagnostics_for_tcp = diagnostics.clone();
    let lifecycle_for_tcp = lifecycle.clone();
    tokio::spawn(async move {
        if let Err(e) = run_mcp_tcp_listener(
            registry_for_tcp,
            diagnostics_for_tcp,
            lifecycle_for_tcp,
            None,
            None,
        )
        .await
        {
            log::error!("TCP MCP listener error: {e:#}");
        }
    });

    // Run the MCP stdio loop on the main task (for the first AI client).
    // This blocks until the AI agent closes stdin (EOF).
    // The stdio client is connection #0 — it registers as an AiAgent too.
    lifecycle.connection_started();
    let result = run_stdio_loop(registry, diagnostics, lifecycle.clone()).await;
    log::info!("Stdio loop ended, checking for active TCP connections before exit");

    // BUG FIX: Don't exit immediately when the stdio client disconnects.
    // If other AI clients are connected via TCP shims, the daemon must stay
    // alive. Wait for the idle watchdog to request shutdown (all connections
    // gone + grace period), or pending forever if idle timeout is 0.
    if lifecycle.active_count() > 0 {
        log::info!(
            "Active TCP connections remain ({}), daemon staying alive",
            lifecycle.active_count()
        );
        // Wait for the idle watchdog to request shutdown.
        while !lifecycle.is_shutdown_requested() {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
        log::info!("Daemon shutdown requested by idle watchdog, exiting");
    } else {
        log::info!("No active TCP connections, daemon exiting");
    }

    // Clean up the MCP port file on exit.
    crate::daemon::remove_mcp_port_file();
    result
}

/// Run the daemon **without** a stdio loop — for the Tauri desktop app.
///
/// The Tauri app is a GUI viewer, not an AI client. It starts the HTTP admin
/// UI server and the TCP MCP listener (so AI clients' shims can connect),
/// but does not run a stdio JSON-RPC loop. This function blocks until the
/// shutdown signal is received (Tauri window close).
///
/// If a daemon is already running (detected via the dashboard port file),
/// the caller should navigate to the existing daemon instead of calling this.
pub async fn run_daemon_no_stdio(
    port_tx: Option<tokio::sync::oneshot::Sender<u16>>,
    ui_dist: Option<std::path::PathBuf>,
    shutdown_rx: Option<tokio::sync::oneshot::Receiver<()>>,
) -> anyhow::Result<()> {
    let diagnostics = Diagnostics::init_logger("android-ui-mcp-server");
    let registry = Arc::new(ToolRegistry::new());
    let lifecycle = DaemonLifecycle::new();
    log::info!("Registered {} tools", registry.tool_count());

    // BUG FIX: Register the Tauri app as a persistent connection so the idle
    // watchdog doesn't shut down the daemon while the Tauri window is open.
    // The Tauri app is a long-lived viewer — it keeps the daemon alive even
    // when no AI clients (stdio or TCP) are connected.
    lifecycle.connection_started();

    // Start the HTTP admin UI server with the shutdown signal.
    let diagnostics_for_http = diagnostics.clone();
    let http_port: Option<u16> = std::env::var("ANDROID_MCP_HTTP_PORT")
        .ok()
        .and_then(|p| p.parse().ok());

    log::info!("Starting HTTP admin UI server (Tauri daemon mode)...");
    let registry_for_http = registry.clone();
    tokio::spawn(async move {
        if let Err(e) = crate::http::server::run_http_server_with_shutdown(
            http_port,
            port_tx,
            ui_dist,
            Some(diagnostics_for_http),
            shutdown_rx,
            Some(registry_for_http),
        )
        .await
        {
            log::error!("HTTP server error: {e:#}");
        }
    });

    // Give the HTTP server a moment to bind.
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;

    // Start the TCP MCP listener (so AI clients' shims can connect).
    log::info!("Starting TCP MCP listener (Tauri daemon mode)...");
    let registry_for_tcp = registry.clone();
    let diagnostics_for_tcp = diagnostics.clone();
    let lifecycle_for_tcp = lifecycle.clone();
    tokio::spawn(async move {
        if let Err(e) = run_mcp_tcp_listener(
            registry_for_tcp,
            diagnostics_for_tcp,
            lifecycle_for_tcp,
            None,
            None,
        )
        .await
        {
            log::error!("TCP MCP listener error: {e:#}");
        }
    });

    // Block until the Tauri process exits. When the Tauri window closes,
    // `.run()` returns and the process exits, cancelling all background tasks.
    // The MCP port file may be left behind — `main.rs` handles stale files on
    // the next startup (TCP probe fails → remove file → start new daemon).
    std::future::pending::<()>().await;

    #[allow(unreachable_code)]
    {
        // Cleanup (unreachable in practice — the process exits via Tauri).
        crate::daemon::remove_mcp_port_file();
        Ok(())
    }
}

/// Run the JSON-RPC 2.0 protocol over stdio (for the first AI client).
///
/// This is a thin wrapper around `run_json_rpc` that uses stdin/stdout and
/// registers the stdio client as AiAgent #0 in Diagnostics.
async fn run_stdio_loop(
    registry: Arc<ToolRegistry>,
    diagnostics: Arc<Diagnostics>,
    lifecycle: DaemonLifecycle,
) -> anyhow::Result<()> {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();
    let agent_id = Arc::new(Mutex::new(None::<String>));

    log::info!("MCP stdio server ready, reading JSON-RPC messages...");

    let result = run_json_rpc(
        stdin,
        stdout,
        registry,
        diagnostics.clone(),
        Some(0), // connection_id 0 = stdio (first client)
        agent_id.clone(),
    )
    .await;

    // Clean up: remove the AiAgent from diagnostics.
    {
        let guard = agent_id.lock().await;
        if let Some(id) = guard.as_ref() {
            diagnostics.remove_ai_agent(id).await;
            log::debug!("Removed stdio AiAgent '{id}' from diagnostics");
        }
    }

    lifecycle.connection_ended();
    result
}

/// Generic JSON-RPC 2.0 protocol handler — works over any async read/write
/// pair (stdio, TCP, etc.).
///
/// Reads line-delimited JSON-RPC messages, dispatches `initialize`,
/// `tools/list`, `tools/call`, and writes responses. On `initialize`, the
/// client's `clientInfo.name` is used to register an `AiAgent` in
/// `Diagnostics` (if `connection_id` and `agent_id_holder` are provided).
///
/// Returns `Ok(())` when the reader returns EOF (client disconnected).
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
                    crate::daemon::register_agent(
                        &diagnostics,
                        conn_id,
                        client_name,
                        &agent_id_holder,
                    )
                    .await;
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
                let track_activity =
                    !tool_name.is_empty() && agent_id_opt.is_some();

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
