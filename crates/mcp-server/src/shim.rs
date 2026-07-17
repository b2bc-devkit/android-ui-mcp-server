//! Shim mode — thin stdio ↔ TCP bridge.
//!
//! When an AI client (Claude, Cursor, …) spawns `android-mcp-server` and a
//! daemon is already running, the binary enters *shim mode*: it connects to
//! the daemon's TCP MCP listener and pipes stdin ↔ TCP ↔ stdout.
//!
//! The shim contains **zero MCP logic** — it is a byte pipe. This keeps the
//! per-client overhead minimal (~0 MB beyond the tokio runtime) while letting
//! the daemon own all ADB/emulator/diagnostics state.
//!
//! If the daemon dies while the shim is connected, the TCP read returns EOF,
//! `tokio::io::copy` completes, and the shim exits. The AI client then
//! respawns `android-mcp-server`, which detects no daemon and starts a new
//! one (recovery time ~1 s).

use anyhow::Context;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::time::timeout;

/// Connect to the daemon at `127.0.0.1:{port}` and bridge stdio ↔ TCP.
///
/// Reads from stdin → writes to daemon TCP socket, and reads from daemon TCP
/// socket → writes to stdout. Both directions run concurrently. The shim
/// exits when the daemon closes the connection (EOF on TCP read) — this
/// means the daemon died and the AI client should respawn a new one.
///
/// If the AI client closes stdin first, the shim shuts down the TCP write
/// half (so the daemon detects the disconnect) and continues draining any
/// pending daemon responses to stdout before exiting.
pub async fn run_shim(port: u16) -> anyhow::Result<()> {
    log::info!("[SHIM] Connecting to daemon at 127.0.0.1:{port}");

    let connect = TcpStream::connect(("127.0.0.1", port));
    let stream = timeout(Duration::from_secs(5), connect)
        .await
        .map_err(|_| anyhow::anyhow!("Timed out connecting to daemon at 127.0.0.1:{port}"))?
        .context("Failed to connect to daemon")?;

    log::info!("[SHIM] Connected to daemon, bridging stdio ↔ TCP");

    let (mut rx, mut tx) = stream.into_split();

    // stdin → daemon, daemon → stdout (concurrently)
    let stdin_to_daemon = async {
        tokio::io::copy(&mut tokio::io::stdin(), &mut tx).await?;
        // stdin EOF — shutdown the write half so the daemon detects disconnect.
        let _ = tx.shutdown().await;
        Ok::<_, std::io::Error>(())
    };
    let daemon_to_stdout = async {
        tokio::io::copy(&mut rx, &mut tokio::io::stdout()).await?;
        Ok::<_, std::io::Error>(())
    };

    tokio::pin!(stdin_to_daemon, daemon_to_stdout);

    // Use `select!` so the shim reacts as soon as EITHER direction closes:
    // - Daemon dies → `daemon_to_stdout` gets EOF → exit immediately (don't
    //   hang waiting for stdin like `try_join!` would).
    // - Client closes stdin → `stdin_to_daemon` completes → drain remaining
    //   daemon responses before exiting (don't lose pending output).
    tokio::select! {
        result = &mut stdin_to_daemon => {
            result?;
            log::debug!("[SHIM] stdin → daemon closed, draining remaining daemon output");
            // Drain any pending daemon → stdout responses before exiting.
            let _ = (&mut daemon_to_stdout).await;
        }
        result = &mut daemon_to_stdout => {
            result?;
            log::debug!("[SHIM] daemon → stdout closed (daemon disconnected)");
        }
    }

    log::info!("[SHIM] Connection closed, exiting");
    Ok(())
}
