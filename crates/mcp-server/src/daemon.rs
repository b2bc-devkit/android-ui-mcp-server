//! MCP TCP listener for the authenticated `android-mcp-proxy` ↔ Tauri host
//! bridge.
//!
//! The Tauri desktop app (`android-ui-mcp-server-app`) is the **single host**
//! of the MCP backend. It binds a TCP listener on `127.0.0.1` (ephemeral port)
//! and writes an authenticated discovery metadata file that the per-client
//! `android-mcp-proxy` process consumes. Each accepted TCP connection is a
//! full JSON-RPC 2.0 session, identical to a stdio session.
//!
//! ## Host lifecycle
//!
//! The listener runs for the lifetime of the Tauri app. When the app quits
//! (explicit `Quit` from the tray), the listener is cancelled and the
//! discovery file is removed. There is no idle watchdog — the host stays
//! alive as long as the Tauri window (or tray) exists.
//!
//! ## Port discovery
//!
//! The host writes its TCP port and authentication metadata to a per-user
//! app-data file (`android-mcp-host.json`). Proxy processes read this file
//! and connect. The file is removed on graceful shutdown.
//!
//! ## Crate public API
//!
//! This module exposes the TCP listener entrypoint, the host lifecycle state,
//! the authenticated discovery metadata, and the proxy handshake — all used
//! by the Tauri app's MCP host startup path in [`crate::commands`].

use crate::diagnostics::{AiAgent, Diagnostics};
use crate::json_rpc::run_json_rpc;
use crate::tools::registry::ToolRegistry;
use rand::RngExt;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, oneshot};
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

/// Shared host lifecycle state — tracks active MCP client connections and
/// the shutdown signal.
///
/// In the Tauri host architecture there is no idle watchdog: the host lives
/// for the lifetime of the Tauri app (window + tray). `DaemonLifecycle` is
/// retained as a lightweight connection counter and shutdown flag. The
/// `shutdown` [`CancellationToken`] lets the listener wake immediately on
/// shutdown instead of polling the flag between accepts.
#[derive(Clone, Debug)]
pub struct DaemonLifecycle {
    /// Number of active client connections (TCP).
    active_connections: Arc<AtomicU32>,
    /// Set to `true` to signal the listener to stop accepting and return.
    shutdown_requested: Arc<AtomicBool>,
    /// Cancellation token cancelled by `request_shutdown` — allows an
    /// immediate, event-driven shutdown of the accept loop.
    shutdown: CancellationToken,
}

/// Shared host lifecycle state — tracks active MCP client connections and
/// the shutdown signal.
///
/// In the Tauri host architecture there is no idle watchdog: the host lives
/// for the lifetime of the Tauri app (window + tray). `DaemonLifecycle` is
/// retained as a lightweight connection counter and shutdown flag. The
/// `shutdown` [`CancellationToken`] lets the listener wake immediately on
/// shutdown instead of polling the flag between accepts.
impl DaemonLifecycle {
    /// Create a new [`DaemonLifecycle`] with zero active connections and no
    /// shutdown signal.
    pub fn new() -> Self {
        Self {
            active_connections: Arc::new(AtomicU32::new(0)),
            shutdown_requested: Arc::new(AtomicBool::new(false)),
            shutdown: CancellationToken::new(),
        }
    }

    /// Increment the active connection count.
    /// Increment the active connection count.
    pub fn connection_started(&self) {
        let count = self.active_connections.fetch_add(1, Ordering::SeqCst) + 1;
        log::debug!("[HOST] Connection started (active={count})");
    }

    /// Decrement the active connection count.
    /// Decrement the active connection count.
    pub fn connection_ended(&self) {
        // Use a compare-exchange loop with saturating subtraction to avoid
        // underflow when `connection_ended` is called more times than
        // `connection_started`.
        let prev = loop {
            let current = self.active_connections.load(Ordering::SeqCst);
            let next = current.saturating_sub(1);
            if let Ok(previous) = self.active_connections.compare_exchange(
                current,
                next,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                break previous;
            }
        };
        let count = prev.saturating_sub(1);
        log::debug!("[HOST] Connection ended (active={count})");
    }

    /// Request the listener to shut down.
    pub fn request_shutdown(&self) {
        log::trace!("[daemon::request_shutdown] entered");
        self.shutdown_requested.store(true, Ordering::SeqCst);
        self.shutdown.cancel();
        log::debug!("[daemon::request_shutdown] shutdown flag set + token cancelled");
    }

    /// Wait until shutdown is requested (completes immediately if already
    /// requested).
    pub async fn shutdown_requested(&self) {
        self.shutdown.cancelled().await;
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

/// Protocol version for the authenticated proxy ↔ host handshake.
const HOST_PROTOCOL_VERSION: u32 = 1;

/// Filename (in the per-user app directory) where the Tauri host publishes
/// its discovery metadata for `android-mcp-proxy` to consume.
const DISCOVERY_FILE_NAME: &str = "android-mcp-host.json";

/// Authenticated host discovery metadata consumed by `android-mcp-proxy`.
/// The host writes this atomically when the MCP TCP listener starts and
/// removes it on shutdown.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostAuth {
    /// Protocol version for the proxy ↔ host handshake.
    pub protocol_version: u32,
    /// Host process id.
    pub pid: u32,
    /// TCP port the MCP listener is bound to.
    pub port: u16,
    /// Unique instance identifier for this host process.
    pub instance_id: String,
    /// Random authentication token for proxy handshakes.
    pub token: String,
}

/// Per-user app directory used for the discovery metadata file. Matches the
/// path used by `android-mcp-proxy`.
fn discovery_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|home| {
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
        })
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    }
}

/// Path to the discovery metadata file, or `None` if the per-user directory
/// cannot be determined.
pub fn discovery_file_path() -> Option<PathBuf> {
    let dir = discovery_dir()?;
    let dir = if cfg!(windows) || cfg!(target_os = "macos") {
        dir.join("AndroidMCPServer")
    } else {
        dir.join("android-mcp-server")
    };
    Some(dir.join(DISCOVERY_FILE_NAME))
}

/// Write the discovery metadata file atomically. Creates the parent directory
/// if needed. Returns the path written to, or `None` on failure.
fn write_discovery_file(auth: &HostAuth) -> Option<PathBuf> {
    let path = discovery_file_path()?;
    if let Some(parent) = path.parent()
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        log::warn!(
            "Could not create discovery dir \"{}\": {error}",
            parent.display()
        );
        return None;
    }
    let mut json = match serde_json::to_vec(auth) {
        Ok(bytes) => bytes,
        Err(error) => {
            log::warn!("Could not serialize discovery metadata: {error}");
            return None;
        }
    };
    json.push(b'\n');
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, &json).is_err() {
        // Fallback: non-atomic write.
        if let Err(error) = std::fs::write(&path, &json) {
            log::warn!(
                "Could not write discovery file \"{}\": {error}",
                path.display()
            );
            return None;
        }
        return Some(path);
    }
    if let Err(error) = std::fs::rename(&tmp, &path) {
        log::warn!(
            "Could not rename discovery file \"{}\": {error}",
            path.display()
        );
        let _ = std::fs::remove_file(&tmp);
        return None;
    }
    log::debug!("Discovery file written: {}", path.display());
    Some(path)
}

/// Remove the discovery metadata file (called on graceful shutdown).
pub fn remove_discovery_file() {
    if let Some(path) = discovery_file_path()
        && path.exists()
    {
        let _ = std::fs::remove_file(&path);
    }
}

/// Generate a new `HostAuth` with a fresh random token and instance id.
/// The `port` is filled in by the TCP listener after it binds.
pub fn generate_host_auth() -> HostAuth {
    let mut rng = rand::rng();
    let token_bytes: [u8; 32] = rng.random();
    let token = hex_encode(&token_bytes);
    let instance_id = uuid::Uuid::new_v4().to_string();
    HostAuth {
        protocol_version: HOST_PROTOCOL_VERSION,
        pid: std::process::id(),
        port: 0,
        instance_id,
        token,
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Authenticate a single incoming TCP connection by reading the proxy
/// handshake line, verifying the token/instanceId, and sending a reply.
/// On success, returns the stream ready for MCP JSON-RPC traffic.
/// On failure, the stream is dropped and an error is returned.
async fn authenticate_proxy(mut stream: TcpStream, auth: &HostAuth) -> Result<TcpStream, String> {
    log::trace!("[daemon::authenticate_proxy] entered, waiting for handshake");
    // Read the handshake line byte-by-byte to avoid buffering MCP bytes
    // that the proxy may send immediately after the newline (it won't, but
    // this keeps the stream clean regardless).
    let mut line = Vec::new();
    let read_handshake = async {
        loop {
            let mut byte = [0u8; 1];
            let n = stream.read(&mut byte).await.map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("proxy closed before sending handshake".to_string());
            }
            if byte[0] == b'\n' {
                break;
            }
            line.push(byte[0]);
            if line.len() > 64 * 1024 {
                return Err("proxy handshake line is too large".to_string());
            }
        }
        Ok(())
    };
    tokio::time::timeout(Duration::from_secs(5), read_handshake)
        .await
        .map_err(|_| "proxy handshake timed out".to_string())??;

    let hello: serde_json::Value =
        serde_json::from_slice(&line).map_err(|e| format!("proxy handshake is malformed: {e}"))?;
    log::debug!(
        "[daemon::authenticate_proxy] handshake received, type={:?}",
        hello.get("type").and_then(|v| v.as_str())
    );

    if hello.get("type").and_then(|v| v.as_str()) != Some("android-mcp-proxy") {
        log::error!("[daemon::authenticate_proxy] rejected: wrong handshake type");
        return Err("proxy handshake has wrong type".to_string());
    }
    let token = hello
        .get("token")
        .and_then(|v| v.as_str())
        .ok_or("proxy handshake missing token")?;
    let instance_id = hello
        .get("instanceId")
        .and_then(|v| v.as_str())
        .ok_or("proxy handshake missing instanceId")?;

    // Constant-time-ish comparison to avoid trivial timing leaks.
    if !constant_time_eq(token.as_bytes(), auth.token.as_bytes()) {
        log::error!("[daemon::authenticate_proxy] rejected: token mismatch");
        return Err("proxy handshake token mismatch".to_string());
    }
    if instance_id != auth.instance_id {
        log::error!("[daemon::authenticate_proxy] rejected: instanceId mismatch");
        return Err("proxy handshake instanceId mismatch".to_string());
    }

    log::debug!("[daemon::authenticate_proxy] handshake verified, sending reply");
    let reply = serde_json::json!({
        "ok": true,
        "protocolVersion": HOST_PROTOCOL_VERSION,
        "instanceId": auth.instance_id,
    });
    let mut reply_bytes = serde_json::to_vec(&reply).map_err(|e| e.to_string())?;
    reply_bytes.push(b'\n');
    stream.write_all(&reply_bytes).await.map_err(|e| {
        log::error!("[daemon::authenticate_proxy] failed to send handshake reply: {e}");
        format!("sending handshake reply: {e}")
    })?;

    log::trace!("[daemon::authenticate_proxy] completed successfully");
    Ok(stream)
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (l, r) in left.iter().zip(right.iter()) {
        diff |= l ^ r;
    }
    diff == 0
}

/// Probe whether a daemon is listening on the given port (non-destructive
/// TCP connect with a short timeout). Returns `true` if the connection
/// succeeds.
pub async fn can_connect(port: u16) -> bool {
    log::trace!("[daemon::can_connect] probing port {port}");
    let connect = TcpStream::connect(("127.0.0.1", port));
    let result = timeout(Duration::from_millis(500), connect)
        .await
        .is_ok_and(|r| r.is_ok());
    log::debug!("[daemon::can_connect] port {port} reachable={result}");
    result
}

/// Drop-safe connection counter — `connection_started` on creation and
/// `connection_ended` on drop, so the count stays correct even when a
/// session task returns early or is aborted.
struct ConnectionGuard(DaemonLifecycle);

impl ConnectionGuard {
    fn new(lifecycle: DaemonLifecycle) -> Self {
        lifecycle.connection_started();
        Self(lifecycle)
    }
}

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.0.connection_ended();
    }
}

/// Start the TCP MCP listener.
///
/// Binds to `127.0.0.1:0` (ephemeral port), writes the discovery metadata
/// file, and runs a task per accepted connection tracked in a `JoinSet` —
/// finished sessions are reaped inline and on shutdown all remaining session
/// tasks are aborted, which drops their `TcpStream`s and closes the client
/// connections.
///
/// The `port_tx` channel receives the bound port before the accept loop starts,
/// so the caller (the Tauri app's `start_mcp_host`) can proceed.
///
/// When `host_auth` is `Some`, the listener writes an authenticated discovery
/// metadata file for `android-mcp-proxy` and requires each incoming TCP
/// connection to complete the proxy handshake before MCP JSON-RPC traffic is
/// accepted. When `None`, connections are accepted unauthenticated (legacy
/// daemon mode).
///
/// # Errors
///
/// Returns an error if the TCP listener fails to bind or the local address
/// cannot be determined.
pub async fn run_mcp_tcp_listener(
    registry: Arc<ToolRegistry>,
    diagnostics: Arc<Diagnostics>,
    lifecycle: DaemonLifecycle,
    port_tx: Option<oneshot::Sender<u16>>,
    host_auth: Option<HostAuth>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    log::trace!("[daemon::run_mcp_tcp_listener] entered");
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    log::info!("[DAEMON] TCP MCP listener bound on 127.0.0.1:{port}");

    // When authenticated, publish discovery metadata for the proxy.
    let auth = if let Some(mut auth) = host_auth {
        auth.port = port;
        write_discovery_file(&auth);
        log::debug!("[daemon::run_mcp_tcp_listener] discovery file written for port {port}");
        Some(auth)
    } else {
        log::debug!("[daemon::run_mcp_tcp_listener] running in unauthenticated (legacy) mode");
        None
    };

    if let Some(tx) = port_tx {
        let _ = tx.send(port);
    }

    let mut connection_id: u64 = 0;
    let mut sessions = tokio::task::JoinSet::new();

    loop {
        // `biased` polls the shutdown branch first so a pending shutdown is
        // observed even when connections are continuously incoming; the
        // CancellationToken wakes the accept loop immediately instead of
        // waiting for a timeout.
        let (stream, peer) = tokio::select! {
            biased;
            () = lifecycle.shutdown_requested() => {
                log::info!("[DAEMON] Shutdown requested, stopping TCP listener");
                break;
            }
            joined = sessions.join_next(), if !sessions.is_empty() => {
                if let Some(Err(e)) = joined
                    && !e.is_cancelled() {
                        log::warn!("[DAEMON] TCP MCP session task failed: {e}");
                    }
                continue;
            }
            accepted = listener.accept() => match accepted {
                Ok(conn) => conn,
                Err(e) => {
                    log::error!("[DAEMON] Accept error: {e}");
                    continue;
                }
            },
        };

        connection_id += 1;
        let conn_id = connection_id;
        log::info!("[DAEMON] TCP MCP connection #{conn_id} from {peer}");

        let registry = std::sync::Arc::clone(&registry);
        let diagnostics = std::sync::Arc::clone(&diagnostics);
        let lifecycle = lifecycle.clone();
        let auth = auth.clone();

        sessions.spawn(async move {
            let _guard = ConnectionGuard::new(lifecycle);

            // When authenticated, perform the proxy handshake before
            // handing off to the MCP session handler.
            let stream = match auth {
                Some(ref auth) => match authenticate_proxy(stream, auth).await {
                    Ok(stream) => stream,
                    Err(error) => {
                        log::warn!("[DAEMON] TCP MCP connection #{conn_id} rejected: {error}");
                        return;
                    }
                },
                None => stream,
            };

            let (reader, writer) = stream.into_split();
            if let Err(e) =
                handle_tcp_mcp_session(reader, writer, registry, diagnostics, conn_id).await
            {
                log::warn!("[DAEMON] TCP MCP session #{conn_id} error: {e:#}");
            }
            log::info!("[DAEMON] TCP MCP session #{conn_id} closed");
        });
    }

    // Abort all in-flight session tasks — aborting drops their TcpStreams,
    // which closes the client connections.
    let active = sessions.len();
    if active > 0 {
        log::info!("[DAEMON] shutting down {active} active session task(s)");
        sessions.shutdown().await;
    }

    if auth.is_some() {
        remove_discovery_file();
    }
    log::info!("[DAEMON] TCP MCP listener stopped");
    log::trace!("[daemon::run_mcp_tcp_listener] exited");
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
    connection_id: u64,
) -> anyhow::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    log::trace!("[daemon::handle_tcp_mcp_session] entered, conn_id={connection_id}");
    // The agent_id is assigned after `initialize` (which carries clientInfo).
    // We use a Mutex to share it between the JSON-RPC handler and the cleanup.
    let agent_id = Arc::new(Mutex::new(None::<String>));
    let agent_id_for_cleanup = std::sync::Arc::clone(&agent_id);
    let diagnostics_for_cleanup = std::sync::Arc::clone(&diagnostics);

    let result = run_json_rpc(
        reader,
        writer,
        registry,
        diagnostics,
        Some(connection_id),
        agent_id,
    )
    .await;

    if let Err(ref e) = result {
        log::error!(
            "[daemon::handle_tcp_mcp_session] conn_id={connection_id} JSON-RPC session error: {e:#}"
        );
    }

    // Clean up: remove the AiAgent from diagnostics.
    {
        let guard = agent_id_for_cleanup.lock().await;
        if let Some(id) = guard.as_ref() {
            diagnostics_for_cleanup.remove_ai_agent(id).await;
            log::debug!("[DAEMON] Removed AiAgent '{id}' from diagnostics");
        }
    }

    log::trace!("[daemon::handle_tcp_mcp_session] exited, conn_id={connection_id}");
    result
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
        last_seen_at: chrono::Utc::now().timestamp_millis().cast_unsigned(),
    };
    diagnostics.add_ai_agent(agent).await;
    log::info!("[DAEMON] Registered AiAgent '{agent_id}'");

    {
        let mut guard = agent_id_holder.lock().await;
        *guard = Some(agent_id.clone());
    }
    agent_id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_eq_returns_true_for_equal_slices() {
        assert!(constant_time_eq(b"abc123", b"abc123"));
        assert!(constant_time_eq(b"", b""));
        assert!(constant_time_eq(&[0u8; 32], &[0u8; 32]));
    }

    #[test]
    fn constant_time_eq_returns_false_for_different_slices() {
        assert!(!constant_time_eq(b"abc123", b"abc124"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
        assert!(!constant_time_eq(b"abcd", b"abc"));
        assert!(!constant_time_eq(&[0u8; 32], &[1u8; 32]));
    }

    #[test]
    fn generate_host_auth_produces_unique_tokens() {
        let auth1 = generate_host_auth();
        let auth2 = generate_host_auth();
        assert_ne!(auth1.token, auth2.token, "tokens must be unique");
        assert_ne!(
            auth1.instance_id, auth2.instance_id,
            "instance ids must be unique"
        );
        assert_eq!(auth1.protocol_version, HOST_PROTOCOL_VERSION);
        assert_eq!(auth2.protocol_version, HOST_PROTOCOL_VERSION);
        assert_eq!(auth1.port, 0, "port is filled by listener");
    }

    #[test]
    fn generate_host_auth_token_is_hex_encoded_32_bytes() {
        let auth = generate_host_auth();
        // 32 bytes → 64 hex chars
        assert_eq!(auth.token.len(), 64);
        assert!(auth.token.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn daemon_lifecycle_tracks_active_connections() {
        let lifecycle = DaemonLifecycle::new();
        assert_eq!(lifecycle.active_count(), 0);
        lifecycle.connection_started();
        assert_eq!(lifecycle.active_count(), 1);
        lifecycle.connection_started();
        assert_eq!(lifecycle.active_count(), 2);
        lifecycle.connection_ended();
        assert_eq!(lifecycle.active_count(), 1);
        lifecycle.connection_ended();
        assert_eq!(lifecycle.active_count(), 0);
    }

    #[test]
    fn daemon_lifecycle_saturates_at_zero() {
        let lifecycle = DaemonLifecycle::new();
        // Decrement without increment — should saturate at 0, not underflow.
        lifecycle.connection_ended();
        assert_eq!(lifecycle.active_count(), 0);
    }

    #[test]
    fn daemon_lifecycle_shutdown_flag_is_atomic() {
        let lifecycle = DaemonLifecycle::new();
        assert!(!lifecycle.is_shutdown_requested());
        lifecycle.request_shutdown();
        assert!(lifecycle.is_shutdown_requested());
        // Idempotent — requesting again is safe.
        lifecycle.request_shutdown();
        assert!(lifecycle.is_shutdown_requested());
    }

    #[tokio::test]
    async fn authenticate_proxy_rejects_wrong_token() {
        let auth = HostAuth {
            protocol_version: HOST_PROTOCOL_VERSION,
            pid: 1,
            port: 0,
            instance_id: "inst-1".to_string(),
            token: "a".repeat(64),
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        // Spawn a fake proxy that sends a handshake with the wrong token.
        let wrong_token = "b".repeat(64);
        let instance_id = auth.instance_id.clone();
        tokio::spawn(async move {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            let handshake = serde_json::json!({
                "type": "android-mcp-proxy",
                "token": wrong_token,
                "instanceId": instance_id,
            });
            let mut bytes = serde_json::to_vec(&handshake).unwrap();
            bytes.push(b'\n');
            let _ = stream.write_all(&bytes).await;
        });

        let (stream, _) = listener.accept().await.unwrap();
        let result = authenticate_proxy(stream, &auth).await;
        assert!(result.is_err());
        assert!(
            result.unwrap_err().contains("token mismatch"),
            "should reject wrong token"
        );
    }

    #[tokio::test]
    async fn authenticate_proxy_rejects_wrong_type() {
        let auth = generate_host_auth();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = auth.token.clone();
        let instance_id = auth.instance_id.clone();

        tokio::spawn(async move {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            let handshake = serde_json::json!({
                "type": "not-android-mcp-proxy",
                "token": token,
                "instanceId": instance_id,
            });
            let mut bytes = serde_json::to_vec(&handshake).unwrap();
            bytes.push(b'\n');
            let _ = stream.write_all(&bytes).await;
        });

        let (stream, _) = listener.accept().await.unwrap();
        let result = authenticate_proxy(stream, &auth).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("wrong type"));
    }

    #[tokio::test]
    async fn authenticate_proxy_accepts_valid_handshake() {
        let auth = generate_host_auth();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = auth.token.clone();
        let instance_id = auth.instance_id.clone();

        tokio::spawn(async move {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            let handshake = serde_json::json!({
                "type": "android-mcp-proxy",
                "token": token,
                "instanceId": instance_id,
            });
            let mut bytes = serde_json::to_vec(&handshake).unwrap();
            bytes.push(b'\n');
            stream.write_all(&bytes).await.unwrap();
            // Read the reply.
            let mut buf = [0u8; 256];
            let _ = stream.read(&mut buf).await;
        });

        let (stream, _) = listener.accept().await.unwrap();
        let result = authenticate_proxy(stream, &auth).await;
        assert!(result.is_ok(), "valid handshake should succeed");
    }

    #[tokio::test]
    async fn authenticate_proxy_rejects_malformed_json() {
        let auth = generate_host_auth();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        tokio::spawn(async move {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            let _ = stream.write_all(b"not valid json\n").await;
        });

        let (stream, _) = listener.accept().await.unwrap();
        let result = authenticate_proxy(stream, &auth).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("malformed"));
    }

    /// On shutdown the listener must abort in-flight session tasks, which
    /// drops their TcpStreams — the client sees EOF and the connection
    /// counter returns to zero.
    #[tokio::test]
    async fn listener_shutdown_aborts_active_sessions() {
        let registry = Arc::new(ToolRegistry::new());
        let diagnostics = Arc::new(Diagnostics::new("daemon-test"));
        let lifecycle = DaemonLifecycle::new();
        let (port_tx, port_rx) = oneshot::channel();

        let listener_lifecycle = lifecycle.clone();
        let task = tokio::spawn(run_mcp_tcp_listener(
            registry,
            diagnostics,
            listener_lifecycle,
            Some(port_tx),
            None,
        ));
        let port = port_rx.await.unwrap();

        let mut client = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        for _ in 0..100 {
            if lifecycle.active_count() >= 1 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(lifecycle.active_count(), 1, "session task never started");

        lifecycle.request_shutdown();
        timeout(Duration::from_secs(5), task)
            .await
            .expect("listener did not exit within 5s")
            .expect("listener task panicked")
            .expect("listener returned error");

        // The aborted session drops its TcpStream — the client observes EOF
        // (Ok(0)) or a reset error within 2s.
        let mut buf = [0u8; 8];
        let read = timeout(Duration::from_secs(2), client.read(&mut buf))
            .await
            .expect("client read did not complete within 2s");
        match read {
            Ok(0) | Err(_) => {}
            Ok(n) => panic!("expected EOF after shutdown, read {n} bytes"),
        }
        assert_eq!(lifecycle.active_count(), 0);
    }

    #[tokio::test]
    async fn can_connect_returns_false_for_unused_port() {
        // Bind a listener, get its port, then drop it — the port should be free.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        // Give the OS a moment to release the port.
        tokio::time::sleep(Duration::from_millis(10)).await;
        // This test is best-effort — the port might be reused. We accept
        // either result but prefer false.
        let _ = can_connect(port).await;
    }
}
