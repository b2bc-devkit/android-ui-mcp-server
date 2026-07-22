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
    log::trace!("discovery_path()");
    if let Some(path) = std::env::var_os("ANDROID_MCP_PROXY_DISCOVERY_PATH") {
        log::debug!("discovery_path: using ANDROID_MCP_PROXY_DISCOVERY_PATH override");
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
    let full_path = path.join(DISCOVERY_FILE);
    log::debug!("discovery_path: {}", full_path.display());
    Ok(full_path)
}

/// Read one complete discovery snapshot. The host must replace this file
/// atomically; parsing the complete byte snapshot prevents observing a
/// partially written JSON document.
fn read_discovery() -> Result<Discovery> {
    log::trace!("read_discovery()");
    let path = discovery_path()?;
    let bytes = std::fs::read(&path)
        .with_context(|| format!("host discovery metadata is absent: {}", path.display()))?;
    let discovery: Discovery = serde_json::from_slice(&bytes)
        .with_context(|| format!("host discovery metadata is malformed: {}", path.display()))?;

    if discovery.protocol_version != PROTOCOL_VERSION {
        log::error!(
            "read_discovery: unsupported protocolVersion {} (expected {})",
            discovery.protocol_version,
            PROTOCOL_VERSION
        );
        bail!(
            "unsupported host protocolVersion {} (expected {})",
            discovery.protocol_version,
            PROTOCOL_VERSION
        );
    }
    if discovery.pid == 0 {
        log::error!("read_discovery: invalid pid");
        bail!("host discovery metadata has invalid pid");
    }
    if discovery.port == 0 {
        log::error!("read_discovery: invalid port");
        bail!("host discovery metadata has invalid port");
    }
    if discovery.instance_id.is_empty() || discovery.instance_id.len() > 256 {
        log::error!(
            "read_discovery: invalid instanceId (len={})",
            discovery.instance_id.len()
        );
        bail!("host discovery metadata has invalid instanceId");
    }
    if discovery.token.is_empty() || discovery.token.len() > 4096 {
        log::error!(
            "read_discovery: invalid token (len={})",
            discovery.token.len()
        );
        bail!("host discovery metadata has invalid token");
    }
    log::debug!(
        "read_discovery: port={}, pid={}, instanceId={}",
        discovery.port,
        discovery.pid,
        discovery.instance_id
    );
    Ok(discovery)
}

async fn authenticate(stream: &mut TcpStream, discovery: &Discovery) -> Result<()> {
    log::trace!("authenticate(port={})", discovery.port);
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
    log::trace!("authenticate: handshake sent ({} bytes)", line.len());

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
                log::error!(
                    "authenticate: host handshake response too large ({} bytes)",
                    reply.len()
                );
                bail!("host handshake response is too large");
            }
        }
        Ok::<_, anyhow::Error>(())
    };
    timeout(HANDSHAKE_TIMEOUT, read_reply)
        .await
        .context("timed out waiting for host handshake")??;

    log::trace!(
        "authenticate: received handshake reply ({} bytes)",
        reply.len()
    );

    let response: HandshakeReply =
        serde_json::from_slice(&reply).context("host handshake response is malformed")?;
    if !response.ok {
        log::error!("authenticate: host rejected proxy handshake");
        bail!("host rejected proxy handshake");
    }
    if response
        .protocol_version
        .is_some_and(|v| v != PROTOCOL_VERSION)
    {
        log::error!("authenticate: protocolVersion mismatch");
        bail!("host handshake protocolVersion mismatch");
    }
    if response
        .instance_id
        .as_deref()
        .is_some_and(|id| id != discovery.instance_id)
    {
        log::error!("authenticate: instanceId mismatch");
        bail!("host handshake instanceId mismatch");
    }
    log::debug!("authenticate: handshake succeeded");
    Ok(())
}

async fn run() -> Result<()> {
    log::trace!("run()");
    let discovery = read_discovery()?;
    let address = ("127.0.0.1", discovery.port);
    log::debug!("run: connecting to 127.0.0.1:{}", discovery.port);
    let mut stream = timeout(CONNECT_TIMEOUT, TcpStream::connect(address))
        .await
        .context("timed out connecting to authenticated Tauri host")?
        .with_context(|| format!("host is not running at 127.0.0.1:{}", discovery.port))?;
    log::debug!("run: TCP connected to 127.0.0.1:{}", discovery.port);

    authenticate(&mut stream, &discovery).await?;
    log::info!("run: authenticated, starting byte forwarding (stdio <-> TCP)");
    let (mut host_read, mut host_write) = stream.into_split();
    let stdin_to_host = async {
        let n = tokio::io::copy(&mut tokio::io::stdin(), &mut host_write).await?;
        log::trace!("run: stdin->host copy ended ({} bytes)", n);
        host_write.shutdown().await
    };
    let host_to_stdout = async {
        let n = tokio::io::copy(&mut host_read, &mut tokio::io::stdout()).await;
        log::trace!(
            "run: host->stdout copy ended ({} bytes)",
            n.as_ref().unwrap_or(&0)
        );
        n
    };
    tokio::pin!(stdin_to_host, host_to_stdout);

    // Match the existing shim: EOF from either side terminates promptly, and
    // stdin EOF gets a half-close so the host can finish pending responses.
    tokio::select! {
        result = &mut stdin_to_host => {
            log::debug!("run: stdin EOF, draining remaining host responses");
            result.context("proxy stdin failed")?;
            // Preserve pending responses after stdin EOF, as the existing shim does.
            host_to_stdout.await.context("proxy stdout failed")?;
        }
        result = &mut host_to_stdout => {
            log::debug!("run: host EOF, proxy shutting down");
            result.context("proxy stdout failed")?;
        },
    }
    log::trace!("run: proxy session ended");
    Ok(())
}

#[tokio::main]
async fn main() {
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .format_timestamp_millis()
        .try_init();
    log::trace!("main: starting android-mcp-proxy");
    if let Err(error) = run().await {
        log::error!("main: proxy failed: {error:#}");
        eprintln!("android-mcp-proxy: {error:#}");
        std::process::exit(1);
    }
    log::trace!("main: proxy exited cleanly");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;
    use tokio::net::TcpListener;

    #[test]
    fn read_discovery_parses_valid_file() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"{{"protocolVersion":1,"pid":{},"port":12345,"instanceId":"inst-abc","token":"deadbeef"}}"#,
            std::process::id()
        )
        .unwrap();
        std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", file.path());
        let result = read_discovery();
        assert!(result.is_ok(), "valid discovery should parse");
        let d = result.unwrap();
        assert_eq!(d.port, 12345);
        assert_eq!(d.instance_id, "inst-abc");
        assert_eq!(d.token, "deadbeef");
        std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH");
    }

    #[test]
    fn read_discovery_rejects_wrong_protocol_version() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"{{"protocolVersion":99,"pid":1,"port":8080,"instanceId":"x","token":"y"}}"#
        )
        .unwrap();
        std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", file.path());
        let result = read_discovery();
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("protocolVersion"));
        std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH");
    }

    #[test]
    fn read_discovery_rejects_missing_file() {
        std::env::set_var(
            "ANDROID_MCP_PROXY_DISCOVERY_PATH",
            "/nonexistent/path/that/does/not/exist.json",
        );
        let result = read_discovery();
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("absent"));
        std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH");
    }

    #[test]
    fn read_discovery_rejects_malformed_json() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "not valid json").unwrap();
        std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", file.path());
        let result = read_discovery();
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("malformed"));
        std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH");
    }

    #[test]
    fn read_discovery_rejects_zero_pid() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"{{"protocolVersion":1,"pid":0,"port":8080,"instanceId":"x","token":"y"}}"#
        )
        .unwrap();
        std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", file.path());
        let result = read_discovery();
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("pid"));
        std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH");
    }

    #[test]
    fn read_discovery_rejects_zero_port() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"{{"protocolVersion":1,"pid":1,"port":0,"instanceId":"x","token":"y"}}"#
        )
        .unwrap();
        std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", file.path());
        let result = read_discovery();
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("port"));
        std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH");
    }

    #[tokio::test]
    async fn authenticate_succeeds_with_valid_reply() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let discovery = Discovery {
            protocol_version: PROTOCOL_VERSION,
            pid: 1,
            port,
            instance_id: "inst-1".to_string(),
            token: "tok-1".to_string(),
        };

        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            // Read handshake line.
            let mut buf = [0u8; 1024];
            let n = sock.read(&mut buf).await.unwrap();
            let line = std::str::from_utf8(&buf[..n]).unwrap();
            assert!(line.contains("android-mcp-proxy"));
            assert!(line.contains("tok-1"));
            // Send reply.
            let reply = serde_json::json!({
                "ok": true,
                "protocolVersion": PROTOCOL_VERSION,
                "instanceId": "inst-1",
            });
            let mut bytes = serde_json::to_vec(&reply).unwrap();
            bytes.push(b'\n');
            sock.write_all(&bytes).await.unwrap();
        });

        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let result = authenticate(&mut stream, &discovery).await;
        assert!(result.is_ok(), "valid handshake should succeed");
    }

    #[tokio::test]
    async fn authenticate_fails_when_host_rejects() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let discovery = Discovery {
            protocol_version: PROTOCOL_VERSION,
            pid: 1,
            port,
            instance_id: "inst-1".to_string(),
            token: "tok-1".to_string(),
        };

        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf).await;
            let reply = serde_json::json!({"ok": false});
            let mut bytes = serde_json::to_vec(&reply).unwrap();
            bytes.push(b'\n');
            let _ = sock.write_all(&bytes).await;
        });

        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let result = authenticate(&mut stream, &discovery).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("rejected"));
    }

    #[tokio::test]
    async fn authenticate_fails_on_protocol_version_mismatch() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let discovery = Discovery {
            protocol_version: PROTOCOL_VERSION,
            pid: 1,
            port,
            instance_id: "inst-1".to_string(),
            token: "tok-1".to_string(),
        };

        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf).await;
            let reply = serde_json::json!({
                "ok": true,
                "protocolVersion": 99,
                "instanceId": "inst-1",
            });
            let mut bytes = serde_json::to_vec(&reply).unwrap();
            bytes.push(b'\n');
            let _ = sock.write_all(&bytes).await;
        });

        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let result = authenticate(&mut stream, &discovery).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("protocolVersion"));
    }

    #[tokio::test]
    async fn authenticate_times_out_when_host_silent() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let discovery = Discovery {
            protocol_version: PROTOCOL_VERSION,
            pid: 1,
            port,
            instance_id: "inst-1".to_string(),
            token: "tok-1".to_string(),
        };

        tokio::spawn(async move {
            let (mut _sock, _) = listener.accept().await.unwrap();
            // Never reply — proxy should time out after HANDSHAKE_TIMEOUT (5s).
            tokio::time::sleep(Duration::from_secs(30)).await;
        });

        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        // Outer timeout is generous (15s) to avoid flakiness under parallel
        // test load; the inner authenticate should still time out at 5s.
        let result = tokio::time::timeout(
            Duration::from_secs(15),
            authenticate(&mut stream, &discovery),
        )
        .await;
        // The inner authenticate should error with "timed out" before our
        // outer timeout fires.
        assert!(
            result.is_ok(),
            "authenticate should return (with error) before outer timeout"
        );
        let inner = result.unwrap();
        assert!(inner.is_err());
        assert!(inner.unwrap_err().to_string().contains("timed out"));
    }
}
