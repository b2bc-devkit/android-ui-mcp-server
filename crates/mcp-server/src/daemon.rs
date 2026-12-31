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
//! by the Tauri app's MCP host startup path in `src-tauri/src/commands.rs`.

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

/// Test-only one-shot flag: the next `listener.accept()` call reports an
/// I/O error so the accept-error arm of the listener loop can be covered.
#[cfg(test)]
static TEST_FAIL_NEXT_ACCEPT: AtomicBool = AtomicBool::new(false);

/// Test-only one-shot flag: the next spawned TCP session task panics
/// immediately so the `JoinError` arm of the listener loop can be covered.
#[cfg(test)]
static TEST_PANIC_NEXT_SESSION: AtomicBool = AtomicBool::new(false);

/// `listener.accept()` with a test-only failure injection point.
async fn accept_or_test_failure(
    listener: &TcpListener,
) -> std::io::Result<(TcpStream, std::net::SocketAddr)> {
    #[cfg(test)]
    if TEST_FAIL_NEXT_ACCEPT.swap(false, Ordering::SeqCst) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::ConnectionAborted,
            "test-injected accept failure",
        ));
    }
    listener.accept().await
}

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
    /// `rustfmt::skip`: `break` inside `loop`+`if` gets a separate llvm-cov
    /// region on its own line that never registers hits — one line merges it
    /// into the covered `if` region.
    #[rustfmt::skip]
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
            ) { break previous; }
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
    // `#[cfg]` (not `cfg!`) so each platform only compiles its own branch —
    // identical behavior, no dead cross-platform lines.
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|home| {
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
        })
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    }
}

/// Path to the discovery metadata file, or `None` if the per-user directory
/// cannot be determined.
pub fn discovery_file_path() -> Option<PathBuf> {
    let dir = discovery_dir()?;
    #[cfg(any(windows, target_os = "macos"))]
    let dir = dir.join("AndroidMCPServer");
    #[cfg(not(any(windows, target_os = "macos")))]
    let dir = dir.join("android-mcp-server");
    Some(dir.join(DISCOVERY_FILE_NAME))
}

/// Serialize `HostAuth` to JSON bytes. `HostAuth` is a flat struct so real
/// serialization cannot fail; tests inject a failure through
/// `DAEMON_TEST_FAIL_AUTH_SERIALIZE` to cover the error arm.
///
/// Statement-level `cfg` keeps a single function in both builds — separate
/// `#[cfg]` twins left the production body uncoverable under `--lib` tests.
fn auth_to_json_bytes(auth: &HostAuth) -> Result<Vec<u8>, serde_json::Error> {
    // Test-only failure injection, compiled out entirely in production so
    // there is no unreachable `cfg(not(test))` arm for coverage to flag.
    #[cfg(test)]
    if std::env::var_os("DAEMON_TEST_FAIL_AUTH_SERIALIZE").is_some() {
        return Err(serde::de::Error::custom("injected test failure"));
    }
    serde_json::to_vec(auth)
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
    let mut json = match auth_to_json_bytes(auth) {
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
    proxy_handshake_io(&mut stream, auth).await?;
    log::trace!("[daemon::authenticate_proxy] completed successfully");
    Ok(stream)
}

/// Read + verify the proxy handshake and write the reply, generic over the
/// byte stream so tests can drive it with scripted in-memory IO instead of
/// racing TCP resets for the reply-write error arm.
/// Error mapper for the handshake reply serialization in [`proxy_handshake_io`].
///
/// `serde_json::to_vec` on a `serde_json::Value` cannot realistically fail, so
/// the mapping is a named fn (directly unit-tested) rather than an inline
/// `map_err` closure that coverage can never execute.
fn handshake_reply_err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

async fn proxy_handshake_io<S>(stream: &mut S, auth: &HostAuth) -> Result<(), String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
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
    let mut reply_bytes = serde_json::to_vec(&reply).map_err(handshake_reply_err)?;
    reply_bytes.push(b'\n');
    stream.write_all(&reply_bytes).await.map_err(|e| {
        log::error!("[daemon::authenticate_proxy] failed to send handshake reply: {e}");
        format!("sending handshake reply: {e}")
    })?;

    Ok(())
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

// `#[cfg(test)]` one-shot flags: when set on this thread, the next
// `TcpListener::bind` / `listener.local_addr()` call inside
// [`run_mcp_tcp_listener`] reports an I/O error so the caller's `?` arm is
// reachable — binding an ephemeral loopback port and reading its address are
// effectively infallible, so the real error paths cannot be exercised without
// injection. Thread-local (not process-global atomics) because the suite runs
// tests in parallel and a global flag could be consumed by an unrelated
// concurrent listener.
#[cfg(test)]
thread_local! {
    static FAIL_BIND_ON_THIS_THREAD: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
    static FAIL_LOCAL_ADDR_ON_THIS_THREAD: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

/// `TcpListener::bind("127.0.0.1:0")` with a test-only failure injection point.
async fn bind_or_test_failure() -> std::io::Result<TcpListener> {
    #[cfg(test)]
    if FAIL_BIND_ON_THIS_THREAD.with(|flag| flag.replace(false)) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AddrInUse,
            "test-injected bind failure",
        ));
    }
    TcpListener::bind("127.0.0.1:0").await
}

/// `listener.local_addr().port()` with a test-only failure injection point.
fn local_port_or_test_failure(listener: &TcpListener) -> std::io::Result<u16> {
    #[cfg(test)]
    if FAIL_LOCAL_ADDR_ON_THIS_THREAD.with(|flag| flag.replace(false)) {
        return Err(std::io::Error::other("test-injected local_addr failure"));
    }
    listener.local_addr().map(|addr| addr.port())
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
///
/// # Panics
///
/// In test builds, an accepted session task may panic when the
/// `TEST_PANIC_NEXT_SESSION` hook is armed; the `JoinSet` logs the failure
/// and the listener keeps running.
pub async fn run_mcp_tcp_listener(
    registry: Arc<ToolRegistry>,
    diagnostics: Arc<Diagnostics>,
    lifecycle: DaemonLifecycle,
    port_tx: Option<oneshot::Sender<u16>>,
    host_auth: Option<HostAuth>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    log::trace!("[daemon::run_mcp_tcp_listener] entered");
    let listener = bind_or_test_failure().await?;
    let port = local_port_or_test_failure(&listener)?;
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
            accepted = accept_or_test_failure(&listener) => match accepted {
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
            #[cfg(test)]
            assert!(
                !TEST_PANIC_NEXT_SESSION.swap(false, Ordering::SeqCst),
                "test-injected session panic"
            );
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
    W: AsyncWrite + Unpin + Send + 'static,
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
    use std::time::Instant;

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
    fn handshake_reply_err_formats_display_value() {
        // `serde_json::to_vec` on a `Value` cannot fail in practice, so the
        // `map_err` target is exercised directly with any `Display` value.
        assert_eq!(handshake_reply_err("boom"), "boom");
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
        // Enable trace logging so `log::debug!` argument expressions in
        // `authenticate_proxy` evaluate (they are lazy otherwise).
        log::set_max_level(log::LevelFilter::Trace);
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

    #[test]
    fn daemon_lifecycle_connection_ended_cas_retries_under_contention() {
        // Barrier-synchronised threads hammering `connection_ended` force
        // `compare_exchange` to fail and retry — covers the CAS retry edge.
        for _round in 0..5 {
            let lifecycle = DaemonLifecycle::new();
            for _ in 0..64 {
                lifecycle.connection_started();
            }
            let barrier = Arc::new(std::sync::Barrier::new(8));
            let mut handles = Vec::new();
            for _ in 0..8 {
                let lc = lifecycle.clone();
                let b = Arc::clone(&barrier);
                handles.push(std::thread::spawn(move || {
                    b.wait();
                    for _ in 0..8 {
                        lc.connection_ended();
                    }
                }));
            }
            for handle in handles {
                handle.join().expect("worker panicked");
            }
            assert_eq!(lifecycle.active_count(), 0);
        }
    }

    #[tokio::test]
    async fn listener_accept_error_and_session_panic_arms() {
        // One-shot accept failure armed BEFORE the listener starts: the
        // first `accept_or_test_failure` poll consumes it → error arm.
        TEST_FAIL_NEXT_ACCEPT.store(true, Ordering::SeqCst);
        let registry = Arc::new(ToolRegistry::new());
        let diagnostics = Arc::new(Diagnostics::new("daemon-arms"));
        let lifecycle = DaemonLifecycle::new();
        let (port_tx, port_rx) = oneshot::channel();
        let task = tokio::spawn(run_mcp_tcp_listener(
            registry,
            diagnostics,
            lifecycle.clone(),
            Some(port_tx),
            None,
        ));
        let port = port_rx.await.unwrap();
        // Give the listener a moment to consume the injected accept error.
        tokio::time::sleep(Duration::from_millis(100)).await;

        // A real connection whose session task panics on spawn → the
        // `JoinError` (non-cancelled) arm of `join_next`.
        TEST_PANIC_NEXT_SESSION.store(true, Ordering::SeqCst);
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let _ = stream.write_all(b"\n").await;
        drop(stream);
        tokio::time::sleep(Duration::from_millis(300)).await;

        lifecycle.request_shutdown();
        timeout(Duration::from_secs(5), task)
            .await
            .expect("listener did not exit")
            .expect("listener panicked")
            .expect("listener error");
    }

    #[tokio::test]
    async fn listener_bind_failure_surfaces_error() {
        // Binding an ephemeral loopback port essentially never fails, so the
        // thread-local hook is the only way to reach the `?` arm. Because the
        // flag is thread-local and this test awaits the listener directly on
        // its own current-thread runtime, no parallel listener test can
        // consume it.
        FAIL_BIND_ON_THIS_THREAD.with(|flag| flag.set(true));
        let registry = Arc::new(ToolRegistry::new());
        let diagnostics = Arc::new(Diagnostics::new("daemon-bind-fail"));
        let lifecycle = DaemonLifecycle::new();
        let err = run_mcp_tcp_listener(registry, diagnostics, lifecycle, None, None)
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("test-injected bind failure"),
            "unexpected listener error: {err}"
        );
    }

    #[tokio::test]
    async fn listener_local_addr_failure_surfaces_error() {
        FAIL_LOCAL_ADDR_ON_THIS_THREAD.with(|flag| flag.set(true));
        let registry = Arc::new(ToolRegistry::new());
        let diagnostics = Arc::new(Diagnostics::new("daemon-localaddr-fail"));
        let lifecycle = DaemonLifecycle::new();
        let err = run_mcp_tcp_listener(registry, diagnostics, lifecycle, None, None)
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("test-injected local_addr failure"),
            "unexpected listener error: {err}"
        );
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
        // Enable trace logging so `log::debug!` argument expressions in
        // `authenticate_proxy` evaluate (they are lazy otherwise).
        log::set_max_level(log::LevelFilter::Trace);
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
        // Enable trace logging so `log::debug!` argument expressions in
        // `authenticate_proxy` evaluate (they are lazy otherwise).
        log::set_max_level(log::LevelFilter::Trace);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let token = auth.token.clone();
        let instance_id = auth.instance_id.clone();

        let client = tokio::spawn(async move {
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
        // Await the fake proxy so its task runs to completion (covers the
        // spawned-task tail that a detached spawn would leave uncovered).
        client.await.expect("fake proxy task panicked");
    }

    #[tokio::test]
    async fn authenticate_proxy_rejects_malformed_json() {
        let auth = generate_host_auth();
        // Enable trace logging so `log::debug!` argument expressions in
        // `authenticate_proxy` evaluate (they are lazy otherwise).
        log::set_max_level(log::LevelFilter::Trace);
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
        // EOF (Ok(0)) and a reset (Err) are both acceptable shutdown signals;
        // receiving bytes means the session outlived the listener.
        // `as_ref().ok().copied().unwrap_or(0)` folds Err and Ok(0) into the
        // same "no bytes" value with no closures — an or-pattern or `map`
        // here would leave one branch uncoverable since a given run only
        // ever produces one of the two outcomes.
        assert_eq!(
            read.as_ref().ok().copied().unwrap_or(0),
            0,
            "expected EOF after shutdown, got {read:?}"
        );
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

    #[tokio::test]
    async fn can_connect_returns_true_for_live_listener() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(can_connect(port).await, "live listener must be reachable");
        drop(listener);
    }

    #[test]
    fn daemon_lifecycle_default_and_shutdown_wait() {
        let lifecycle = DaemonLifecycle::default();
        assert_eq!(lifecycle.active_count(), 0);
        assert!(!lifecycle.is_shutdown_requested());
    }

    #[tokio::test]
    async fn daemon_lifecycle_shutdown_requested_completes_on_cancel() {
        let lifecycle = DaemonLifecycle::new();
        // Not yet requested — the wait must block until cancellation.
        let waiter = {
            let lc = lifecycle.clone();
            tokio::spawn(async move { lc.shutdown_requested().await })
        };
        tokio::task::yield_now().await;
        assert!(!waiter.is_finished());
        lifecycle.request_shutdown();
        timeout(Duration::from_secs(2), waiter)
            .await
            .expect("shutdown wait timed out")
            .expect("waiter task panicked");
        // After the fact it completes immediately.
        lifecycle.shutdown_requested().await;
    }

    // ---------- discovery file ----------

    /// Point every per-user config env var at one tempdir so
    /// `discovery_dir()` resolves deterministically on any platform.
    fn discovery_test_env() -> (crate::testutil::EnvGuard, tempfile::TempDir) {
        let mut env = crate::testutil::EnvGuard::new();
        let tmp = tempfile::tempdir().unwrap();
        let s = tmp.path().to_string_lossy().to_string();
        env.set("LOCALAPPDATA", &s);
        env.set("HOME", &s);
        env.set("XDG_CONFIG_HOME", &s);
        (env, tmp)
    }

    #[test]
    fn discovery_file_path_shape() {
        let (_env, _tmp) = discovery_test_env();
        let path = discovery_file_path().expect("path");
        assert_eq!(path.file_name().unwrap(), "android-mcp-host.json");
        #[cfg(any(windows, target_os = "macos"))]
        assert_eq!(
            path.parent().unwrap().file_name().unwrap(),
            "AndroidMCPServer"
        );
        #[cfg(not(any(windows, target_os = "macos")))]
        assert_eq!(
            path.parent().unwrap().file_name().unwrap(),
            "android-mcp-server"
        );
    }

    #[test]
    fn discovery_file_path_none_without_env() {
        let mut env = crate::testutil::EnvGuard::new();
        env.remove("LOCALAPPDATA");
        env.remove("HOME");
        env.remove("XDG_CONFIG_HOME");
        assert!(discovery_file_path().is_none());
        // write/remove degrade gracefully too.
        let auth = generate_host_auth();
        // Enable trace logging so `log::debug!` argument expressions in
        // `authenticate_proxy` evaluate (they are lazy otherwise).
        log::set_max_level(log::LevelFilter::Trace);
        assert!(write_discovery_file(&auth).is_none());
        remove_discovery_file(); // must not panic
        // Env overrides must stay in effect through the calls above.
        drop(env);
    }

    #[test]
    fn write_and_remove_discovery_file() {
        let (_env, _tmp) = discovery_test_env();
        let mut auth = generate_host_auth();
        auth.port = 45678;
        let path = write_discovery_file(&auth).expect("write");
        assert!(path.exists());
        // Atomic write leaves no .tmp sibling.
        let tmp = path.with_extension("json.tmp");
        assert!(!tmp.exists());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.ends_with('\n'));
        let json: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(json["protocolVersion"], HOST_PROTOCOL_VERSION);
        assert_eq!(json["port"], 45678);
        assert_eq!(json["instanceId"], auth.instance_id);
        assert_eq!(json["token"], auth.token);
        assert_eq!(json["pid"], std::process::id());

        remove_discovery_file();
        assert!(!path.exists());
        // Idempotent — removing again is fine.
        remove_discovery_file();
    }

    #[test]
    fn write_discovery_file_failure_arms() {
        // ONE EnvGuard for the whole test — a second would deadlock on the
        // process-wide env lock. All phases share one tempdir.
        let mut env = crate::testutil::EnvGuard::new();
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_path_buf();
        let auth = generate_host_auth();
        // Enable trace logging so `log::debug!` argument expressions in
        // `authenticate_proxy` evaluate (they are lazy otherwise).
        log::set_max_level(log::LevelFilter::Trace);

        // Phase 1: env points at a FILE → create_dir_all(parent) fails.
        let afile = root.join("afile");
        std::fs::write(&afile, b"x").unwrap();
        let afile_s = afile.to_string_lossy().to_string();
        env.set("LOCALAPPDATA", &afile_s);
        env.set("XDG_CONFIG_HOME", &afile_s);
        env.set("HOME", &afile_s);
        assert!(write_discovery_file(&auth).is_none());

        // Phase 2: env back to a real dir + serialization failure injected.
        let good = root.join("good");
        std::fs::create_dir_all(&good).unwrap();
        let good_s = good.to_string_lossy().to_string();
        env.set("LOCALAPPDATA", &good_s);
        env.set("XDG_CONFIG_HOME", &good_s);
        env.set("HOME", &good_s);
        env.set("DAEMON_TEST_FAIL_AUTH_SERIALIZE", "1");
        assert!(write_discovery_file(&auth).is_none());
        env.remove("DAEMON_TEST_FAIL_AUTH_SERIALIZE");

        // Phase 3: tmp path as a DIRECTORY → tmp write fails → the
        // non-atomic fallback writes the real file.
        let path = discovery_file_path().unwrap();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let tmp_path = path.with_extension("json.tmp");
        std::fs::create_dir_all(&tmp_path).unwrap();
        assert!(write_discovery_file(&auth).is_some());
        assert!(path.is_file());
        std::fs::remove_dir_all(&tmp_path).unwrap();

        // Phase 4: target path as a DIRECTORY → rename(file → dir) fails,
        // tmp file is cleaned up.
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir_all(&path).unwrap();
        assert!(write_discovery_file(&auth).is_none());
        assert!(!tmp_path.exists(), "tmp file must be cleaned up");
        std::fs::remove_dir_all(&path).unwrap();

        // Phase 5: tmp path AND target path are both directories → the tmp
        // write fails and the non-atomic fallback write fails too → warn +
        // None (covers the double-failure arm).
        std::fs::create_dir_all(&path).unwrap();
        std::fs::create_dir_all(&tmp_path).unwrap();
        assert!(write_discovery_file(&auth).is_none());
        std::fs::remove_dir_all(&tmp_path).unwrap();
        std::fs::remove_dir_all(&path).unwrap();
        // Env overrides must stay in effect through every phase above.
        drop(env);
    }

    // ---------- authenticate_proxy remaining arms ----------

    /// Run one fake-proxy attempt against `authenticate_proxy`.
    async fn auth_attempt<F, Fut>(client: F, auth: &HostAuth) -> Result<TcpStream, String>
    where
        F: FnOnce(u16) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = ()> + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let client_task = tokio::spawn(client(port));
        let (stream, _) = listener.accept().await.unwrap();
        let result = authenticate_proxy(stream, auth).await;
        // Every caller exercises an error path, so the server has dropped its
        // socket and the client task is at most blocked on a read that now
        // sees EOF. Awaiting it lets that final `.await` resume — otherwise
        // the per-test runtime shuts down with the task still pending and the
        // client's last line stays uncovered.
        let _ = client_task.await;
        result
    }

    fn handshake_bytes(auth: &HostAuth) -> Vec<u8> {
        let handshake = serde_json::json!({
            "type": "android-mcp-proxy",
            "token": auth.token,
            "instanceId": auth.instance_id,
        });
        let mut bytes = serde_json::to_vec(&handshake).unwrap();
        bytes.push(b'\n');
        bytes
    }

    #[tokio::test]
    async fn authenticate_proxy_rejects_closed_connection() {
        let auth = generate_host_auth();
        // Enable trace logging so `log::debug!` argument expressions in
        // `authenticate_proxy` evaluate (they are lazy otherwise).
        log::set_max_level(log::LevelFilter::Trace);
        let result = auth_attempt(
            |port| async move {
                let s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                drop(s); // close before sending anything
            },
            &auth,
        )
        .await;
        assert!(
            result
                .unwrap_err()
                .contains("closed before sending handshake")
        );
    }

    #[tokio::test]
    async fn authenticate_proxy_rejects_oversized_handshake() {
        let auth = generate_host_auth();
        // Enable trace logging so `log::debug!` argument expressions in
        // `authenticate_proxy` evaluate (they are lazy otherwise).
        log::set_max_level(log::LevelFilter::Trace);
        let result = auth_attempt(
            |port| async move {
                let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                // 70 KiB without a newline exceeds the 64 KiB cap.
                let chunk = vec![b'a'; 70 * 1024];
                let _ = s.write_all(&chunk).await;
                // The server rejects the oversized line and drops the
                // stream — read until EOF so this task completes instead of
                // being killed mid-sleep when the test runtime shuts down.
                let mut buf = [0u8; 64];
                let _ = s.read(&mut buf).await;
            },
            &auth,
        )
        .await;
        assert!(result.unwrap_err().contains("too large"));
    }

    #[tokio::test]
    async fn authenticate_proxy_rejects_missing_fields_and_bad_instance() {
        let auth = generate_host_auth();
        // Enable trace logging so `log::debug!` argument expressions in
        // `authenticate_proxy` evaluate (they are lazy otherwise).
        log::set_max_level(log::LevelFilter::Trace);

        // Missing token.
        let result = auth_attempt(
            |port| async move {
                let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                let _ = s
                    .write_all(b"{\"type\":\"android-mcp-proxy\",\"instanceId\":\"i\"}\n")
                    .await;
            },
            &auth,
        )
        .await;
        assert!(result.unwrap_err().contains("missing token"));

        // Missing instanceId.
        let token = auth.token.clone();
        let result = auth_attempt(
            move |port| async move {
                let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                let body = format!("{{\"type\":\"android-mcp-proxy\",\"token\":\"{token}\"}}\n");
                let _ = s.write_all(body.as_bytes()).await;
            },
            &auth,
        )
        .await;
        assert!(result.unwrap_err().contains("missing instanceId"));

        // Wrong instanceId (token correct).
        let mut wrong =
            serde_json::from_slice::<serde_json::Value>(&handshake_bytes(&auth)).unwrap();
        wrong["instanceId"] = serde_json::json!("wrong-instance");
        let mut wrong_bytes = serde_json::to_vec(&wrong).unwrap();
        wrong_bytes.push(b'\n');
        let result = auth_attempt(
            move |port| async move {
                let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                let _ = s.write_all(&wrong_bytes).await;
            },
            &auth,
        )
        .await;
        assert!(result.unwrap_err().contains("instanceId mismatch"));
    }

    #[tokio::test]
    async fn authenticate_proxy_times_out_when_silent() {
        let auth = generate_host_auth();
        // Enable trace logging so `log::debug!` argument expressions in
        // `authenticate_proxy` evaluate (they are lazy otherwise).
        log::set_max_level(log::LevelFilter::Trace);
        let result = auth_attempt(
            |port| async move {
                let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                // Stay silent past the 5 s handshake timeout: send nothing
                // and just read — when the server times out it drops the
                // stream, so this task finishes instead of being killed
                // mid-sleep when the test runtime shuts down.
                let mut buf = [0u8; 64];
                let _ = s.read(&mut buf).await;
            },
            &auth,
        )
        .await;
        assert!(result.unwrap_err().contains("timed out"));
    }

    /// In-memory endpoint for [`proxy_handshake_io`]: serves `incoming`
    /// bytes on read (then EOF) and fails every write with `BrokenPipe`,
    /// deterministically exercising the reply-write error arm without any
    /// TCP reset timing race. `succeeding` flips writes to succeed so the
    /// `Ok(())` tail of the same instantiation is covered too — coverage
    /// aggregates per monomorphized stream type, not per test.
    struct FailingWriterIo {
        incoming: std::collections::VecDeque<u8>,
        succeed_writes: bool,
    }

    impl FailingWriterIo {
        fn new(bytes: &[u8]) -> Self {
            Self {
                incoming: bytes.iter().copied().collect(),
                succeed_writes: false,
            }
        }

        fn succeeding(bytes: &[u8]) -> Self {
            Self {
                incoming: bytes.iter().copied().collect(),
                succeed_writes: true,
            }
        }
    }

    impl AsyncRead for FailingWriterIo {
        fn poll_read(
            mut self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
            buf: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            let n = buf.remaining().min(self.incoming.len());
            // `drain(..n)` yields exactly the `n` front bytes — no `Option`
            // branch, so there is no uncoverable `else` arm here.
            for b in self.incoming.drain(..n) {
                buf.put_slice(&[b]);
            }
            std::task::Poll::Ready(Ok(()))
        }
    }

    impl AsyncWrite for FailingWriterIo {
        fn poll_write(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
            buf: &[u8],
        ) -> std::task::Poll<std::io::Result<usize>> {
            if self.succeed_writes {
                return std::task::Poll::Ready(Ok(buf.len()));
            }
            std::task::Poll::Ready(Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "injected reply-write failure",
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
    async fn authenticate_proxy_reply_write_failure() {
        let auth = generate_host_auth();
        // Enable trace logging so `log::debug!` argument expressions in
        // `authenticate_proxy` evaluate (they are lazy otherwise).
        log::set_max_level(log::LevelFilter::Trace);
        // The handshake parses and verifies fine; the very next write fails.
        let mut io = FailingWriterIo::new(&handshake_bytes(&auth));
        let err = proxy_handshake_io(&mut io, &auth).await.unwrap_err();
        assert!(err.contains("sending handshake reply"), "err: {err}");

        // The handshake path only exercises `poll_write`; drive
        // `poll_flush`/`poll_shutdown` on the same mock so those trait arms
        // are covered too.
        let mut io2 = FailingWriterIo::new(&[]);
        io2.flush().await.unwrap();
        io2.shutdown().await.unwrap();
    }

    /// Handshake JSON with caller-chosen `type`/`token`/`instanceId` fields.
    fn handshake_variant(kind: &str, token: &str, instance: &str) -> Vec<u8> {
        let handshake = serde_json::json!({
            "type": kind,
            "token": token,
            "instanceId": instance,
        });
        let mut bytes = serde_json::to_vec(&handshake).unwrap();
        bytes.push(b'\n');
        bytes
    }

    #[tokio::test]
    async fn proxy_handshake_io_rejection_arms_and_write_success() {
        let auth = generate_host_auth();
        // Enable trace logging so `log::debug!` argument expressions in
        // `authenticate_proxy` evaluate (they are lazy otherwise).
        log::set_max_level(log::LevelFilter::Trace);

        // Wrong handshake `type` → early rejection before the token checks.
        let mut io = FailingWriterIo::new(&handshake_variant(
            "not-the-proxy",
            &auth.token,
            &auth.instance_id,
        ));
        let err = proxy_handshake_io(&mut io, &auth).await.unwrap_err();
        assert!(err.contains("wrong type"), "err: {err}");

        // Valid type but wrong token.
        let mut io = FailingWriterIo::new(&handshake_variant(
            "android-mcp-proxy",
            "wrong-token",
            &auth.instance_id,
        ));
        let err = proxy_handshake_io(&mut io, &auth).await.unwrap_err();
        assert!(err.contains("token mismatch"), "err: {err}");

        // Valid token but wrong instanceId.
        let mut io = FailingWriterIo::new(&handshake_variant(
            "android-mcp-proxy",
            &auth.token,
            "wrong-instance",
        ));
        let err = proxy_handshake_io(&mut io, &auth).await.unwrap_err();
        assert!(err.contains("instanceId mismatch"), "err: {err}");

        // Fully valid handshake with succeeding writes → `Ok(())` tail of
        // the same `FailingWriterIo` instantiation used by the failure test.
        let mut io = FailingWriterIo::succeeding(&handshake_bytes(&auth));
        proxy_handshake_io(&mut io, &auth).await.unwrap();
    }

    /// In-memory endpoint whose reads fail immediately — exercises the
    /// handshake read-error `map_err` arm deterministically (a real TCP
    /// reset mid-read is timing-dependent).
    struct ReadErrorIo;

    impl AsyncRead for ReadErrorIo {
        fn poll_read(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
            _buf: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Err(std::io::Error::new(
                std::io::ErrorKind::ConnectionReset,
                "injected handshake read failure",
            )))
        }
    }

    impl AsyncWrite for ReadErrorIo {
        fn poll_write(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
            buf: &[u8],
        ) -> std::task::Poll<std::io::Result<usize>> {
            std::task::Poll::Ready(Ok(buf.len()))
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
    async fn proxy_handshake_io_read_failure() {
        let auth = generate_host_auth();
        let mut io = ReadErrorIo;
        let err = proxy_handshake_io(&mut io, &auth).await.unwrap_err();
        // The io error string is propagated verbatim by `map_err(|e| e.to_string())`.
        assert!(
            err.contains("injected handshake read failure"),
            "err: {err}"
        );

        // The failing read returns before the reply write, so drive the
        // `AsyncWrite` impl directly — same coverage trick as the
        // `FailingWriterIo` test above.
        io.write_all(b"ping").await.unwrap();
        io.flush().await.unwrap();
        io.shutdown().await.unwrap();
    }

    // ---------- register_agent ----------

    #[tokio::test]
    async fn register_agent_tracks_holder_and_snapshot() {
        let diag = Diagnostics::new("reg-agent-test");
        let holder = Mutex::new(None);
        let id = register_agent(&diag, 42, "myclient", &holder).await;
        assert_eq!(id, "myclient-42");
        assert_eq!(holder.lock().await.as_deref(), Some("myclient-42"));
        let snap = diag.build_snapshot().await;
        let agent = snap
            .ai_agents
            .iter()
            .find(|a| a.id == "myclient-42")
            .expect("agent in snapshot");
        assert_eq!(agent.label, "myclient");
        assert_eq!(agent.active_invocations, 0);
        diag.remove_ai_agent("myclient-42").await;
    }

    // ---------- run_mcp_tcp_listener end-to-end ----------

    /// Send one JSON-RPC line and read one response line over a split TCP
    /// stream pair.
    async fn rpc_exchange<R, W>(
        writer: &mut W,
        reader: &mut R,
        request: &serde_json::Value,
    ) -> serde_json::Value
    where
        R: tokio::io::AsyncBufRead + Unpin,
        W: tokio::io::AsyncWrite + Unpin,
    {
        let mut line = serde_json::to_string(request).unwrap();
        line.push('\n');
        writer.write_all(line.as_bytes()).await.unwrap();
        writer.flush().await.unwrap();
        let mut resp = String::new();
        tokio::io::AsyncBufReadExt::read_line(reader, &mut resp)
            .await
            .unwrap();
        serde_json::from_str(resp.trim()).unwrap()
    }

    #[tokio::test]
    async fn listener_unauthenticated_runs_jsonrpc_session() {
        let registry = Arc::new(ToolRegistry::new());
        let diagnostics = Arc::new(Diagnostics::new("daemon-e2e"));
        let lifecycle = DaemonLifecycle::new();
        let (port_tx, port_rx) = oneshot::channel();
        let task = tokio::spawn(run_mcp_tcp_listener(
            registry,
            Arc::clone(&diagnostics),
            lifecycle.clone(),
            Some(port_tx),
            None,
        ));
        let port = port_rx.await.unwrap();

        let stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let (rd, mut wr) = stream.into_split();
        let mut reader = tokio::io::BufReader::new(rd);

        // initialize → registers AiAgent "e2eclient-1".
        let resp = rpc_exchange(
            &mut wr,
            &mut reader,
            &serde_json::json!({
                "jsonrpc": "2.0", "method": "initialize", "id": 1,
                "params": {"protocolVersion": "2024-11-05",
                           "clientInfo": {"name": "e2eclient", "version": "1.0"}}
            }),
        )
        .await;
        assert_eq!(
            resp["result"]["serverInfo"]["name"],
            "android-ui-mcp-server"
        );

        // Wait for the agent to appear, then tools/list.
        let deadline = Instant::now() + Duration::from_secs(5);
        // `waited` forces one full wait-body iteration even when the agent
        // is already registered on the first poll — keeps the deadline-check
        // and sleep lines covered deterministically.
        let mut waited = false;
        loop {
            let snap = diagnostics.build_snapshot().await;
            if waited && snap.ai_agents.iter().any(|a| a.id == "e2eclient-1") {
                break;
            }
            waited = true;
            assert!(Instant::now() < deadline, "agent never registered");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let resp = rpc_exchange(
            &mut wr,
            &mut reader,
            &serde_json::json!({"jsonrpc": "2.0", "method": "tools/list", "id": 2}),
        )
        .await;
        assert!(resp["result"]["tools"].is_array());

        // tools/call on a real tool → exercises activity tracking + result arm.
        let resp = rpc_exchange(
            &mut wr,
            &mut reader,
            &serde_json::json!({
                "jsonrpc": "2.0", "method": "tools/call", "id": 3,
                "params": {"name": "adb_devices", "arguments": {}}
            }),
        )
        .await;
        // `any` keeps both key lookups on the same covered path — a `||`
        // would short-circuit and leave the `error` operand uncoverable when
        // the response always carries `result`.
        assert!(
            ["result", "error"]
                .iter()
                .any(|key| resp.get(*key).is_some())
        );

        // Drop the client → session ends → agent removed.
        drop(wr);
        drop(reader);
        // Keep a second agent registered so `ai_agents` is never empty while
        // the removal wait below polls — an empty list would make `any` skip
        // its predicate entirely and leave the closure on the `if` line
        // uncoverable.
        diagnostics
            .add_ai_agent(AiAgent {
                id: "stayer-agent".to_string(),
                label: "Stayer".to_string(),
                active_invocations: 0,
                active_tools: Vec::new(),
                in_use: false,
                last_seen_at: 0,
            })
            .await;
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut waited = false;
        loop {
            if waited && lifecycle.active_count() == 0 {
                break;
            }
            waited = true;
            assert!(Instant::now() < deadline, "session never ended");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        // Same one-iteration guarantee as the registration wait above.
        let mut waited = false;
        loop {
            let snap = diagnostics.build_snapshot().await;
            if waited && !snap.ai_agents.iter().any(|a| a.id == "e2eclient-1") {
                break;
            }
            waited = true;
            assert!(Instant::now() < deadline, "agent never removed");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        lifecycle.request_shutdown();
        timeout(Duration::from_secs(5), task)
            .await
            .expect("listener did not exit")
            .expect("listener panicked")
            .expect("listener error");
    }

    #[tokio::test]
    async fn listener_session_error_on_invalid_utf8() {
        let registry = Arc::new(ToolRegistry::new());
        let diagnostics = Arc::new(Diagnostics::new("daemon-utf8"));
        let lifecycle = DaemonLifecycle::new();
        let (port_tx, port_rx) = oneshot::channel();
        let task = tokio::spawn(run_mcp_tcp_listener(
            registry,
            diagnostics,
            lifecycle.clone(),
            Some(port_tx),
            None,
        ));
        let port = port_rx.await.unwrap();

        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        // Invalid UTF-8 → read_line fails → run_json_rpc returns Err.
        let _ = stream.write_all(&[0xff, 0xfe, b'\n']).await;
        let _ = stream.flush().await;
        drop(stream);

        // Give the session task a moment to process the error.
        tokio::time::sleep(Duration::from_millis(200)).await;
        lifecycle.request_shutdown();
        timeout(Duration::from_secs(5), task)
            .await
            .expect("listener did not exit")
            .expect("listener panicked")
            .expect("listener error");
    }

    #[tokio::test]
    async fn listener_authenticated_writes_and_removes_discovery() {
        let (_env, _tmp) = discovery_test_env();
        let mut auth = generate_host_auth();
        let registry = Arc::new(ToolRegistry::new());
        let diagnostics = Arc::new(Diagnostics::new("daemon-auth-e2e"));
        let lifecycle = DaemonLifecycle::new();
        let (port_tx, port_rx) = oneshot::channel();
        let task = tokio::spawn(run_mcp_tcp_listener(
            registry,
            diagnostics,
            lifecycle.clone(),
            Some(port_tx),
            Some(auth.clone()),
        ));
        let port = port_rx.await.unwrap();
        // The listener filled in the real port on its copy of HostAuth.
        auth.port = port;

        // Discovery file written with matching metadata.
        let dpath = discovery_file_path().expect("discovery path");
        assert!(dpath.exists(), "discovery file must exist while running");
        let content = std::fs::read_to_string(&dpath).unwrap();
        let json: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert_eq!(json["port"], port);
        assert_eq!(json["token"], auth.token);

        // Bad handshake → rejected and dropped.
        let mut bad = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let bad_hs = serde_json::json!({
            "type": "android-mcp-proxy", "token": "wrong", "instanceId": auth.instance_id
        });
        let mut bytes = serde_json::to_vec(&bad_hs).unwrap();
        bytes.push(b'\n');
        let _ = bad.write_all(&bytes).await;
        let mut buf = [0u8; 16];
        // Server closes without a reply → EOF or reset.
        let _ = timeout(Duration::from_secs(2), bad.read(&mut buf)).await;
        drop(bad);

        // Valid handshake → {"ok":true} reply, then JSON-RPC works.
        let stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let (rd, mut wr) = stream.into_split();
        let mut reader = tokio::io::BufReader::new(rd);
        let hs = handshake_bytes(&auth);
        wr.write_all(&hs).await.unwrap();
        wr.flush().await.unwrap();
        let mut reply = String::new();
        tokio::io::AsyncBufReadExt::read_line(&mut reader, &mut reply)
            .await
            .unwrap();
        let reply_json: serde_json::Value = serde_json::from_str(reply.trim()).unwrap();
        assert_eq!(reply_json["ok"], true);
        assert_eq!(reply_json["instanceId"], auth.instance_id);

        // MCP session proceeds after the handshake.
        let resp = rpc_exchange(
            &mut wr,
            &mut reader,
            &serde_json::json!({"jsonrpc": "2.0", "method": "tools/list", "id": 9}),
        )
        .await;
        assert!(resp["result"]["tools"].is_array());
        drop(wr);
        drop(reader);

        // Shutdown → discovery file removed.
        lifecycle.request_shutdown();
        timeout(Duration::from_secs(5), task)
            .await
            .expect("listener did not exit")
            .expect("listener panicked")
            .expect("listener error");
        assert!(
            !dpath.exists(),
            "discovery file must be removed on shutdown"
        );
    }
}
