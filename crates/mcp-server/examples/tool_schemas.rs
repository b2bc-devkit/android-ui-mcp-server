//! Export all registered MCP tool definitions as JSON for documentation tooling.

use std::io::{self, Write};

fn main() -> io::Result<()> {
    let registry = mcp_server::tools::registry::ToolRegistry::new();
    let definitions: Vec<_> = registry
        .list_definitions()
        .iter()
        .map(|definition| (**definition).clone())
        .collect();
    let stdout = io::stdout();
    let mut stdout = stdout.lock();
    serde_json::to_writer(&mut stdout, &definitions)?;
    stdout.write_all(b"\n")
}
