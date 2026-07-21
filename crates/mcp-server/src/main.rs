//! Android UI MCP Server — binary entry point.
//!
//! Auto-detects whether to run as a **daemon** or a **shim**:
//!
//! - **Daemon** (no existing daemon): starts the HTTP admin UI server, the TCP
//!   MCP listener (for other AI clients' shims), and the stdio JSON-RPC loop
//!   (for the first AI client). Owns all shared state.
//!
//! - **Shim** (daemon already running): connects to the daemon's TCP MCP
//!   listener and bridges stdin ↔ TCP ↔ stdout. Zero MCP logic, minimal
//!   overhead. This is what subsequent AI clients spawn.
//!
//! The detection uses a port file (`$TMPDIR/android-ui-mcp-server.mcp-port`)
//! plus a TCP probe. If the port file exists but the daemon doesn't respond,
//! the stale file is removed and a new daemon starts.
//!
//! ## Environment variables
//!
//! - `ANDROID_MCP_FORCE_STANDALONE=1` — always run as daemon, never shim
//!   (for debugging / isolated installations).
//! - `ANDROID_MCP_DISABLE_HTTP` — skip the HTTP admin UI (headless daemon).
//! - `ANDROID_MCP_DAEMON_IDLE_TIMEOUT_SECS` — grace period after the last
//!   client disconnects before the daemon shuts down (default: 30).

use mcp_server::daemon::{can_connect, read_mcp_port_file, remove_mcp_port_file};
use mcp_server::diagnostics::Diagnostics;
use mcp_server::run_server;
use mcp_server::shim::run_shim;

#[cfg(feature = "dhat-heap")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

// `timeout` is used by `can_connect` internally; no direct use needed in main.

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    #[cfg(feature = "dhat-heap")]
    let _profiler = dhat::Profiler::new_heap();

    Diagnostics::init_logger("android-ui-mcp-server");

    log::info!("Android UI MCP Server (Rust) starting...");

    // Force standalone mode (always daemon, never shim).
    let force_standalone = std::env::var_os("ANDROID_MCP_FORCE_STANDALONE").is_some();

    if !force_standalone {
        // Check if a daemon is already running.
        if let Some(port) = read_mcp_port_file() {
            if can_connect(port).await {
                log::info!("Daemon already running on port {port}, starting shim mode");
                return run_shim(port).await;
            }
            // Port file exists but daemon is unreachable — stale file.
            log::warn!("Stale MCP port file found (port {port}), removing and starting daemon");
            remove_mcp_port_file();
        }
    }

    log::info!("No daemon running, starting daemon mode");
    run_server().await
}
