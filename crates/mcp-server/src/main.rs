use mcp_server::diagnostics::Diagnostics;
use mcp_server::run_server;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    Diagnostics::init_logger("android-ui-mcp-server");

    log::info!("Android UI MCP Server (Rust) starting...");
    run_server().await
}
