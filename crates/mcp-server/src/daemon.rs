//! Daemon mode — TCP MCP listener for thin stdio shims.
//!
//! When `android-mcp-server` starts and no daemon is running, it becomes the
//! daemon: it starts the HTTP admin UI server (as before) **and** a TCP MCP
//! listener that accepts connections from shim processes spawned by other AI
//! clients. Each TCP connection is a full JSON-RPC 2.0 session, identical to
//! the stdio session the first client uses.
//!
//! ## Daemon lifecycle
//!
//! The daemon stays alive as long as at least one client (stdio or TCP) is
//! connected. When the last client disconnects, a configurable grace period
//! (default 30 s) starts. If no new client connects within the grace period,
//! the daemon shuts down gracefully. This prevents orphan processes while
//! tolerating brief gaps between client connections.
//!
//! ## Port discovery
//!
//! The daemon writes its TCP MCP port to `$TMPDIR/android-ui-mcp-server.mcp-port`.
//! Shim processes read this file and connect. The file is removed on graceful
//! shutdown.

use crate::diagnostics::{AiAgent, Diagnostics};
use crate::server::run_json_rpc;
use crate::tools::registry::ToolRegistry;
use socketioxide::SocketIo;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{oneshot, Mutex, RwLock};
use tokio::time::timeout;

/// Default grace period (seconds) after the last client disconnects before
/// the daemon shuts down. Overridable via `ANDROID_MCP_DAEMON_IDLE_TIMEOUT_SECS`.
const DEFAULT_IDLE_TIMEOUT_SECS: u64 = 30;

/// Filename in the system temp dir where the daemon's TCP MCP port is written.
const MCP_PORT_FILE_NAME: &str = "android-ui-mcp-server.mcp-port";

/// Shared daemon lifecycle state — tracks active connections and manages
/// graceful shutdown after an idle grace period.
#[derive(Clone)]
pub struct DaemonLifecycle {
    /// Number of active client connections (stdio + TCP).
    active_connections: Arc<AtomicU32>,
    /// When the last connection disconnected, if any. Used by the idle
    /// watchdog to determine if the grace period has elapsed.
    last_disconnect: Arc<RwLock<Option<Instant>>>,
    /// Set to `true` to signal the daemon to shut down.
    shutdown_requested: Arc<AtomicBool>,
}

impl DaemonLifecycle {
    pub fn new() -> Self {
        Self {
            active_connections: Arc::new(AtomicU32::new(0)),
            last_disconnect: Arc::new(RwLock::new(None)),
            shutdown_requested: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Increment the active connection count. Clears any pending idle timer.
    pub fn connection_started(&self) {
        let count = self.active_connections.fetch_add(1, Ordering::SeqCst) + 1;
        log::debug!("[DAEMON] Connection started (active={count})");
        if count == 1 {
            // First connection — clear the idle timer.
            if let Ok(mut guard) = self.last_disconnect.try_write() {
                *guard = None;
            }
        }
    }

    /// Decrement the active connection count. Records the disconnect time
    /// if this was the last connection.
    pub fn connection_ended(&self) {
        let prev = self.active_connections.fetch_sub(1, Ordering::SeqCst);
        let count = prev.saturating_sub(1);
        log::debug!("[DAEMON] Connection ended (active={count})");
        if count == 0 {
            if let Ok(mut guard) = self.last_disconnect.try_write() {
                *guard = Some(Instant::now());
            }
        }
    }

    /// Request the daemon to shut down.
    pub fn request_shutdown(&self) {
        self.shutdown_requested.store(true, Ordering::SeqCst);
    }

    /// Check if shutdown has been requested.
    pub fn is_shutdown_requested(&self) -> bool {
        self.shutdown_requested.load(Ordering::SeqCst)
    }

    /// Current active connection count.
    pub fn active_count(&self) -> u32 {
        self.active_connections.load(Ordering::SeqCst)
    }
}

impl Default for DaemonLifecycle {
    fn default() -> Self {
        Self::new()
    }
}

/// Path to the MCP port file in the system temp dir.
pub fn mcp_port_file_path() -> PathBuf {
    std::env::temp_dir().join(MCP_PORT_FILE_NAME)
}

/// Read the MCP port from the port file, if it exists.
pub fn read_mcp_port_file() -> Option<u16> {
    let path = mcp_port_file_path();
    let content = std::fs::read_to_string(&path).ok()?;
    content.trim().parse::<u16>().ok()
}

/// Write the MCP port to the port file.
fn write_mcp_port_file(port: u16) {
    let path = mcp_port_file_path();
    if let Err(e) = std::fs::write(&path, port.to_string()) {
        log::warn!("Could not write MCP port file \"{}\": {e}", path.display());
    } else {
        log::debug!("MCP port file written: {} → {port}", path.display());
    }
}

/// Remove the MCP port file (called on graceful shutdown).
pub fn remove_mcp_port_file() {
    let path = mcp_port_file_path();
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
}

/// Probe whether a daemon is listening on the given port (non-destructive
/// TCP connect with a short timeout). Returns `true` if the connection
/// succeeds.
pub async fn can_connect(port: u16) -> bool {
    let connect = TcpStream::connect(("127.0.0.1", port));
    timeout(Duration::from_millis(500), connect)
        .await
        .is_ok_and(|r| r.is_ok())
}

/// Start the TCP MCP listener. Binds to `127.0.0.1:0` (ephemeral port),
/// writes the port to the port file, and spawns a task per accepted connection.
///
/// The `port_tx` channel receives the bound port before the accept loop starts,
/// so the caller (the daemon's `run_server`) can proceed.
pub async fn run_mcp_tcp_listener(
    registry: Arc<ToolRegistry>,
    diagnostics: Arc<Diagnostics>,
    lifecycle: DaemonLifecycle,
    socket_io: Option<SocketIo>,
    port_tx: Option<oneshot::Sender<u16>>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    write_mcp_port_file(port);
    log::info!("[DAEMON] TCP MCP listener bound on 127.0.0.1:{port}");

    if let Some(tx) = port_tx {
        let _ = tx.send(port);
    }

    // Spawn the idle watchdog.
    let lifecycle_for_watchdog = lifecycle.clone();
    let idle_timeout = idle_timeout_secs();
    tokio::spawn(idle_watchdog(lifecycle_for_watchdog, idle_timeout));

    let mut connection_id: u64 = 0;

    loop {
        // Check for shutdown before accepting.
        if lifecycle.is_shutdown_requested() {
            log::info!("[DAEMON] Shutdown requested, stopping TCP listener");
            break;
        }

        let accept = listener.accept();
        let (stream, peer) = match timeout(Duration::from_secs(5), accept).await {
            Ok(Ok(conn)) => conn,
            Ok(Err(e)) => {
                log::error!("[DAEMON] Accept error: {e}");
                continue;
            }
            Err(_) => {
                // Timeout — loop back to check shutdown.
                continue;
            }
        };

        connection_id += 1;
        let conn_id = connection_id;
        log::info!("[DAEMON] TCP MCP connection #{conn_id} from {peer}");

        let registry = registry.clone();
        let diagnostics = diagnostics.clone();
        let lifecycle = lifecycle.clone();
        let socket_io = socket_io.clone();

        tokio::spawn(async move {
            lifecycle.connection_started();
            let (reader, writer) = stream.into_split();
            if let Err(e) = handle_tcp_mcp_session(
                reader,
                writer,
                registry,
                diagnostics,
                socket_io,
                conn_id,
            )
            .await
            {
                log::warn!("[DAEMON] TCP MCP session #{conn_id} error: {e:#}");
            }
            lifecycle.connection_ended();
            log::info!("[DAEMON] TCP MCP session #{conn_id} closed");
        });
    }

    remove_mcp_port_file();
    log::info!("[DAEMON] TCP MCP listener stopped");
    Ok(())
}

/// Handle a single TCP MCP session: JSON-RPC 2.0 over line-delimited TCP,
/// with AiAgent registration in Diagnostics.
///
/// This is the TCP equivalent of `run_stdio_loop` — it delegates to the
/// generic `run_json_rpc` for the protocol logic, then cleans up the
/// AiAgent registration on disconnect.
async fn handle_tcp_mcp_session<R, W>(
    reader: R,
    writer: W,
    registry: Arc<ToolRegistry>,
    diagnostics: Arc<Diagnostics>,
    _socket_io: Option<SocketIo>,
    connection_id: u64,
) -> anyhow::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    // The agent_id is assigned after `initialize` (which carries clientInfo).
    // We use a Mutex to share it between the JSON-RPC handler and the cleanup.
    let agent_id = Arc::new(Mutex::new(None::<String>));
    let agent_id_for_cleanup = agent_id.clone();
    let diagnostics_for_cleanup = diagnostics.clone();

    let result = run_json_rpc(reader, writer, registry, diagnostics, Some(connection_id), agent_id).await;

    // Clean up: remove the AiAgent from diagnostics.
    {
        let guard = agent_id_for_cleanup.lock().await;
        if let Some(id) = guard.as_ref() {
            diagnostics_for_cleanup.remove_ai_agent(id).await;
            log::debug!("[DAEMON] Removed AiAgent '{id}' from diagnostics");
        }
    }

    result
}

/// Background task that monitors the daemon's idle state. If no connections
/// are active for longer than the grace period, requests shutdown.
async fn idle_watchdog(lifecycle: DaemonLifecycle, idle_timeout_secs: u64) {
    if idle_timeout_secs == 0 {
        log::info!("[DAEMON] Idle watchdog disabled (timeout=0)");
        return;
    }

    let check_interval = Duration::from_secs(5);
    let idle_timeout = Duration::from_secs(idle_timeout_secs);
    log::info!("[DAEMON] Idle watchdog started (grace period={idle_timeout_secs}s)");

    loop {
        tokio::time::sleep(check_interval).await;

        if lifecycle.is_shutdown_requested() {
            break;
        }

        if lifecycle.active_count() > 0 {
            continue;
        }

        // No active connections — check if the grace period has elapsed.
        let should_shutdown = {
            let guard = lifecycle.last_disconnect.read().await;
            guard.is_some_and(|disconnect_time| disconnect_time.elapsed() >= idle_timeout)
        };

        if should_shutdown {
            log::info!(
                "[DAEMON] Idle for {idle_timeout_secs}s with no connections, requesting shutdown"
            );
            lifecycle.request_shutdown();
            break;
        }
    }
}

/// Read the idle timeout from the environment, falling back to the default.
fn idle_timeout_secs() -> u64 {
    std::env::var("ANDROID_MCP_DAEMON_IDLE_TIMEOUT_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_IDLE_TIMEOUT_SECS)
}

/// Register an AiAgent in diagnostics after `initialize` is received.
/// Called from within `run_json_rpc` via a callback.
pub async fn register_agent(
    diagnostics: &Diagnostics,
    connection_id: u64,
    client_name: &str,
    agent_id_holder: &Mutex<Option<String>>,
) -> String {
    let agent_id = format!("{client_name}-{connection_id}");
    let agent = AiAgent {
        id: agent_id.clone(),
        label: client_name.to_string(),
        active_invocations: 0,
        active_tools: Vec::new(),
        in_use: false,
        last_seen_at: chrono::Utc::now().timestamp_millis() as u64,
    };
    diagnostics.add_ai_agent(agent).await;
    log::info!("[DAEMON] Registered AiAgent '{agent_id}'");

    {
        let mut guard = agent_id_holder.lock().await;
        *guard = Some(agent_id.clone());
    }
    agent_id
}
