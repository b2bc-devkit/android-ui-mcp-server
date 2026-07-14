use mcp_server::run_server;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    log::info!("Android UI MCP Server (Rust) starting...");
    run_server().await
}
