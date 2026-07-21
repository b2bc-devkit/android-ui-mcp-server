//! A small authenticated stdio-to-TCP bridge for the Tauri host.
//!
//! The proxy deliberately contains no MCP, Tauri, or ADB code.  It reads a
//! host discovery record, authenticates one TCP connection, and then copies
//! bytes in both directions.  Consequently JSON-RPC line framing is preserved
//! exactly (the handshake is the only line interpreted by this process).

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

const DISCOVERY_FILE: &str = "android-mcp-host.json";
const PROTOCOL_VERSION: u32 = 1;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Discovery {
    #[serde(rename = "protocolVersion")]
    protocol_version: u32,
    pid: u32,
    port: u16,
    #[serde(rename = "instanceId")]
    instance_id: String,
    token: String,
}

#[derive(Debug, Deserialize)]
struct HandshakeReply {
    ok: bool,
    #[serde(rename = "protocolVersion", default)]
    protocol_version: Option<u32>,
    #[serde(rename = "instanceId", default)]
    instance_id: Option<String>,
}

fn discovery_path() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("ANDROID_MCP_PROXY_DISCOVERY_PATH") {
        return Ok(PathBuf::from(path));
    }

    let path = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .context("LOCALAPPDATA is not set")?
            .join("AndroidMCPServer")
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .context("HOME is not set")?
            .join("Library")
            .join("Application Support")
            .join("AndroidMCPServer")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .context("XDG_CONFIG_HOME or HOME is not set")?
            .join("android-mcp-server")
    };
    Ok(path.join(DISCOVERY_FILE))
}

/// Read one complete discovery snapshot. The host must replace this file
/// atomically; parsing the complete byte snapshot prevents observing a
/// partially written JSON document.
fn read_discovery() -> Result<Discovery> {
    let path = discovery_path()?;
    let bytes = std::fs::read(&path)
        .with_context(|| format!("host discovery metadata is absent: {}", path.display()))?;
    let discovery: Discovery = serde_json::from_slice(&bytes)
        .with_context(|| format!("host discovery metadata is malformed: {}", path.display()))?;

    if discovery.protocol_version != PROTOCOL_VERSION {
        bail!(
            "unsupported host protocolVersion {} (expected {})",
            discovery.protocol_version,
            PROTOCOL_VERSION
        );
    }
    if discovery.pid == 0 {
        bail!("host discovery metadata has invalid pid");
    }
    if discovery.port == 0 {
        bail!("host discovery metadata has invalid port");
    }
    if discovery.instance_id.is_empty() || discovery.instance_id.len() > 256 {
        bail!("host discovery metadata has invalid instanceId");
    }
    if discovery.token.is_empty() || discovery.token.len() > 4096 {
        bail!("host discovery metadata has invalid token");
    }
    Ok(discovery)
}

async fn authenticate(stream: &mut TcpStream, discovery: &Discovery) -> Result<()> {
    // Handshake is line-delimited JSON, before any client bytes are proxied.
    let hello = serde_json::json!({
        "type": "android-mcp-proxy",
        "protocolVersion": PROTOCOL_VERSION,
        "pid": discovery.pid,
        "instanceId": discovery.instance_id,
        "token": discovery.token,
    });
    let mut line = serde_json::to_vec(&hello)?;
    line.push(b'\n');
    stream
        .write_all(&line)
        .await
        .context("sending host handshake")?;

    let mut reply = Vec::new();
    let read_reply = async {
        loop {
            let mut byte = [0; 1];
            stream.read_exact(&mut byte).await?;
            reply.push(byte[0]);
            if byte[0] == b'\n' {
                break;
            }
            if reply.len() > 64 * 1024 {
                bail!("host handshake response is too large");
            }
        }
        Ok::<_, anyhow::Error>(())
    };
    timeout(HANDSHAKE_TIMEOUT, read_reply)
        .await
        .context("timed out waiting for host handshake")??;

    let response: HandshakeReply =
        serde_json::from_slice(&reply).context("host handshake response is malformed")?;
    if !response.ok {
        bail!("host rejected proxy handshake");
    }
    if response
        .protocol_version
        .is_some_and(|v| v != PROTOCOL_VERSION)
    {
        bail!("host handshake protocolVersion mismatch");
    }
    if response
        .instance_id
        .as_deref()
        .is_some_and(|id| id != discovery.instance_id)
    {
        bail!("host handshake instanceId mismatch");
    }
    Ok(())
}

async fn run() -> Result<()> {
    let discovery = read_discovery()?;
    let address = ("127.0.0.1", discovery.port);
    let mut stream = timeout(CONNECT_TIMEOUT, TcpStream::connect(address))
        .await
        .context("timed out connecting to authenticated Tauri host")?
        .with_context(|| format!("host is not running at 127.0.0.1:{}", discovery.port))?;

    authenticate(&mut stream, &discovery).await?;
    let (mut host_read, mut host_write) = stream.into_split();
    let stdin_to_host = async {
        tokio::io::copy(&mut tokio::io::stdin(), &mut host_write).await?;
        host_write.shutdown().await
    };
    let host_to_stdout = async { tokio::io::copy(&mut host_read, &mut tokio::io::stdout()).await };
    tokio::pin!(stdin_to_host, host_to_stdout);

    // Match the existing shim: EOF from either side terminates promptly, and
    // stdin EOF gets a half-close so the host can finish pending responses.
    tokio::select! {
        result = &mut stdin_to_host => {
            result.context("proxy stdin failed")?;
            // Preserve pending responses after stdin EOF, as the existing shim does.
            host_to_stdout.await.context("proxy stdout failed")?;
        }
        result = &mut host_to_stdout => { result.context("proxy stdout failed")?; },
    }
    Ok(())
}

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("android-mcp-proxy: {error:#}");
        std::process::exit(1);
    }
}
