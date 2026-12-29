#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

//! A small authenticated stdio-to-TCP bridge for the Tauri host.
//!
//! The proxy deliberately contains no MCP, Tauri, or ADB code.  It reads a
//! host discovery record, starting the companion Tauri binary when no usable
//! host is present, authenticates one TCP connection, and then copies bytes in
//! both directions.  Consequently JSON-RPC line framing is preserved exactly
//! (the handshake is the only line interpreted by this process).

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

const DISCOVERY_FILE: &str = "android-mcp-host.json";
const PROTOCOL_VERSION: u32 = 1;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const HOST_START_TIMEOUT: Duration = Duration::from_secs(10);
const HOST_START_POLL_INTERVAL: Duration = Duration::from_millis(100);
/// Internal launch marker shared with the Tauri host. The host uses it to
/// tell proxy-triggered activations apart from a user launching the app
/// manually, so concurrent MCP client startups can race into the
/// single-instance guard without opening the dashboard.
const MCP_PROXY_LAUNCH_ARG: &str = "--mcp-proxy-launch";

#[cfg(windows)]
const HOST_EXECUTABLE_FILE_NAME: &str = "android-ui-mcp-server.exe";
#[cfg(not(windows))]
const HOST_EXECUTABLE_FILE_NAME: &str = "android-ui-mcp-server";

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

    // `#[cfg]` blocks (rather than `cfg!` in an `if` expression) keep the
    // other platforms' code out of this platform's binary entirely.
    #[cfg(windows)]
    let path = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .context("LOCALAPPDATA is not set")?
        .join("AndroidMCPServer");
    #[cfg(target_os = "macos")]
    let path = std::env::var_os("HOME")
        .map(PathBuf::from)
        .context("HOME is not set")?
        .join("Library")
        .join("Application Support")
        .join("AndroidMCPServer");
    #[cfg(all(unix, not(target_os = "macos")))]
    let path = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .context("XDG_CONFIG_HOME or HOME is not set")?
        .join("android-mcp-server");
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

fn host_executable_next_to(proxy_exe: &Path) -> Option<PathBuf> {
    let candidate = proxy_exe.parent()?.join(HOST_EXECUTABLE_FILE_NAME);
    candidate.is_file().then_some(candidate)
}

fn host_executable_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    host_executable_next_to(&exe)
}

fn host_command(path: &Path) -> std::process::Command {
    let mut command = std::process::Command::new(path);
    command.arg(MCP_PROXY_LAUNCH_ARG);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn spawn_host_detached(path: &Path) -> Result<()> {
    log::info!("spawn_host_detached: launching {}", path.display());
    let child = host_command(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .with_context(|| format!("failed to start MCP host {}", path.display()))?;
    log::debug!(
        "spawn_host_detached: host process started (pid={})",
        child.id()
    );
    Ok(())
}

async fn connect_once() -> Result<TcpStream> {
    let discovery = read_discovery()?;
    let address = ("127.0.0.1", discovery.port);
    log::debug!("connect_once: connecting to 127.0.0.1:{}", discovery.port);
    let mut stream = timeout(CONNECT_TIMEOUT, TcpStream::connect(address))
        .await
        .context("timed out connecting to authenticated Tauri host")?
        .with_context(|| format!("host is not running at 127.0.0.1:{}", discovery.port))?;
    log::debug!(
        "connect_once: TCP connected to 127.0.0.1:{}",
        discovery.port
    );

    authenticate(&mut stream, &discovery).await?;
    Ok(stream)
}

async fn connect_or_start_host_with_launcher(
    host_executable: Option<PathBuf>,
    launch_host: impl FnOnce(&Path) -> Result<()>,
    host_start_timeout: Duration,
) -> Result<TcpStream> {
    let first_error = match connect_once().await {
        Ok(stream) => return Ok(stream),
        Err(error) => error,
    };
    let Some(host_executable) = host_executable else {
        return Err(first_error);
    };
    let first_error_text = format!("{first_error:#}");
    if let Err(error) = launch_host(&host_executable) {
        return Err(error.context(format!(
            "could not start MCP host {} after connection failure: {first_error_text}",
            host_executable.display()
        )));
    }
    log::info!(
        "connect_or_start_host: launched {}; waiting for MCP host",
        host_executable.display()
    );

    let started = tokio::time::Instant::now();
    let mut last_error = first_error;
    loop {
        if started.elapsed() >= host_start_timeout {
            return Err(last_error.context(format!(
                "MCP host did not become ready within {host_start_timeout:?} after launching {}",
                host_executable.display()
            )));
        }
        tokio::time::sleep(HOST_START_POLL_INTERVAL).await;
        match connect_once().await {
            Ok(stream) => {
                log::info!("connect_or_start_host: MCP host is ready");
                return Ok(stream);
            }
            Err(error) => {
                last_error = error;
            }
        }
    }
}

async fn connect_or_start_host() -> Result<TcpStream> {
    connect_or_start_host_with_launcher(
        host_executable_path(),
        spawn_host_detached,
        HOST_START_TIMEOUT,
    )
    .await
}

async fn run() -> Result<()> {
    log::trace!("run()");
    let stream = connect_or_start_host().await?;
    log::info!("run: authenticated, starting byte forwarding (stdio <-> TCP)");
    let (host_read, host_write) = stream.into_split();
    bridge_halves(
        host_read,
        host_write,
        tokio::io::stdin(),
        tokio::io::stdout(),
    )
    .await
}

/// Copies bytes between the authenticated host stream halves and the
/// process's stdin/stdout until either direction reaches EOF.
///
/// Extracted from `run` so tests can drive the forwarding loop with
/// in-memory streams instead of the real process stdio. `input` plays the
/// role of stdin and `output` the role of stdout.
async fn bridge_halves<HR, HW, R, W>(
    mut host_read: HR,
    mut host_write: HW,
    mut input: R,
    mut output: W,
) -> Result<()>
where
    HR: tokio::io::AsyncRead + Unpin,
    HW: tokio::io::AsyncWrite + Unpin,
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    let stdin_to_host = async {
        let n = tokio::io::copy(&mut input, &mut host_write).await?;
        log::trace!("run: stdin->host copy ended ({n} bytes)");
        host_write.shutdown().await
    };
    let host_to_stdout = async {
        let n = tokio::io::copy(&mut host_read, &mut output).await;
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

/// Print the package version for `--version` / `-V` invocations — the
/// Homebrew formula test block and user diagnostics both rely on it.
fn print_version() {
    println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
}

#[tokio::main]
async fn main() {
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--version" || arg == "-V")
    {
        print_version();
        return;
    }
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

    // Process-wide env mutation must be serialized across parallel tests.
    // tokio's Mutex is used so async tests can hold the guard across .await.
    static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    #[test]
    fn print_version_outputs_package_version() {
        print_version();
    }

    /// `log` macros skip evaluating their arguments when no logger is
    /// installed (max_level == Off). Installing a trace-level logger makes
    /// those argument expressions execute so coverage can see them.
    fn ensure_log() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let _ = env_logger::Builder::from_env(
                env_logger::Env::default().default_filter_or("trace"),
            )
            .try_init();
        });
    }

    fn read_discovery_with_path(path: impl AsRef<std::ffi::OsStr>) -> Result<Discovery> {
        ensure_log();
        let _guard = ENV_LOCK.blocking_lock();
        // SAFETY: guarded by ENV_LOCK; no other thread reads/writes env concurrently in tests.
        unsafe { std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", path) };
        let result = read_discovery();
        // SAFETY: guarded by ENV_LOCK; no other thread reads/writes env concurrently in tests.
        unsafe { std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH") };
        result
    }

    #[test]
    fn read_discovery_parses_valid_file() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"{{"protocolVersion":1,"pid":{},"port":12345,"instanceId":"inst-abc","token":"deadbeef"}}"#,
            std::process::id()
        )
        .unwrap();
        let result = read_discovery_with_path(file.path());
        assert!(result.is_ok(), "valid discovery should parse");
        let d = result.unwrap();
        assert_eq!(d.port, 12345);
        assert_eq!(d.instance_id, "inst-abc");
        assert_eq!(d.token, "deadbeef");
    }

    #[test]
    fn discovery_path_uses_env_override() {
        let _guard = ENV_LOCK.blocking_lock();
        let file = NamedTempFile::new().unwrap();
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", file.path()) };
        let result = discovery_path();
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH") };
        let path = result.unwrap();
        assert_eq!(path, file.path());
    }

    #[test]
    fn discovery_path_without_override_uses_platform_dir() {
        let _guard = ENV_LOCK.blocking_lock();
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH") };
        let result = discovery_path();
        let path = result.unwrap();
        assert_eq!(path.file_name().unwrap(), "android-mcp-host.json");
        // On Windows the parent must be %LOCALAPPDATA%\AndroidMCPServer.
        #[cfg(windows)]
        {
            let local = std::env::var_os("LOCALAPPDATA").unwrap();
            assert_eq!(
                path.parent().unwrap(),
                std::path::Path::new(&local).join("AndroidMCPServer")
            );
        }
    }

    #[test]
    fn read_discovery_rejects_empty_instance_id() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"{{"protocolVersion":1,"pid":1,"port":8080,"instanceId":"","token":"y"}}"#
        )
        .unwrap();
        let result = read_discovery_with_path(file.path());
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("instanceId"));
    }

    #[test]
    fn read_discovery_rejects_oversized_instance_id() {
        let long_id = "x".repeat(300);
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"{{"protocolVersion":1,"pid":1,"port":8080,"instanceId":"{long_id}","token":"y"}}"#
        )
        .unwrap();
        let result = read_discovery_with_path(file.path());
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("instanceId"));
    }

    #[test]
    fn read_discovery_rejects_empty_token() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"{{"protocolVersion":1,"pid":1,"port":8080,"instanceId":"x","token":""}}"#
        )
        .unwrap();
        let result = read_discovery_with_path(file.path());
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("token"));
    }

    #[test]
    fn read_discovery_rejects_oversized_token() {
        let long_token = "x".repeat(5000);
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"{{"protocolVersion":1,"pid":1,"port":8080,"instanceId":"x","token":"{long_token}"}}"#
        )
        .unwrap();
        let result = read_discovery_with_path(file.path());
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("token"));
    }

    #[test]
    fn read_discovery_rejects_wrong_protocol_version() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"{{"protocolVersion":99,"pid":1,"port":8080,"instanceId":"x","token":"y"}}"#
        )
        .unwrap();
        let result = read_discovery_with_path(file.path());
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("protocolVersion"));
    }

    #[test]
    fn read_discovery_rejects_missing_file() {
        let result = read_discovery_with_path("/nonexistent/path/that/does/not/exist.json");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("absent"));
    }

    #[test]
    fn read_discovery_rejects_malformed_json() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "not valid json").unwrap();
        let result = read_discovery_with_path(file.path());
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("malformed"));
    }

    #[test]
    fn read_discovery_rejects_zero_pid() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"{{"protocolVersion":1,"pid":0,"port":8080,"instanceId":"x","token":"y"}}"#
        )
        .unwrap();
        let result = read_discovery_with_path(file.path());
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("pid"));
    }

    #[test]
    fn read_discovery_rejects_zero_port() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            r#"{{"protocolVersion":1,"pid":1,"port":0,"instanceId":"x","token":"y"}}"#
        )
        .unwrap();
        let result = read_discovery_with_path(file.path());
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("port"));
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

        // Signal lets the fake host finish so its task's last line executes.
        let (done_tx, done_rx) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(async move {
            let (mut _sock, _) = listener.accept().await.unwrap();
            // Never reply — proxy should time out after HANDSHAKE_TIMEOUT (5s).
            let _ = done_rx.await;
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
        // Let the fake host task run to completion for coverage.
        let _ = done_tx.send(());
        let _ = tokio::time::timeout(Duration::from_secs(5), server).await;
    }

    /// Spawns a fake host that reads the handshake line, replies with
    /// `reply`, then closes the socket.
    async fn spawn_handshake_host(reply: serde_json::Value) -> u16 {
        ensure_log();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = sock.read(&mut buf).await;
            let mut bytes = serde_json::to_vec(&reply).unwrap();
            bytes.push(b'\n');
            let _ = sock.write_all(&bytes).await;
            drop(sock);
        });
        port
    }

    fn test_discovery(port: u16) -> Discovery {
        Discovery {
            protocol_version: PROTOCOL_VERSION,
            pid: 1,
            port,
            instance_id: "inst-1".to_string(),
            token: "tok-1".to_string(),
        }
    }

    #[tokio::test]
    async fn authenticate_fails_on_instance_id_mismatch() {
        let port =
            spawn_handshake_host(serde_json::json!({"ok": true, "instanceId": "other-instance"}))
                .await;
        let discovery = test_discovery(port);
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let result = authenticate(&mut stream, &discovery).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("instanceId"));
    }

    #[tokio::test]
    async fn authenticate_accepts_reply_without_optional_fields() {
        let port = spawn_handshake_host(serde_json::json!({"ok": true})).await;
        let discovery = test_discovery(port);
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let result = authenticate(&mut stream, &discovery).await;
        assert!(result.is_ok(), "reply without optional fields should pass");
    }

    #[tokio::test]
    async fn authenticate_fails_on_malformed_reply() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf).await;
            let _ = sock.write_all(b"this is not json\n").await;
        });
        let discovery = test_discovery(port);
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let result = authenticate(&mut stream, &discovery).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("malformed"));
    }

    #[tokio::test]
    async fn authenticate_fails_on_oversized_reply() {
        ensure_log();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (done_tx, done_rx) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf).await;
            // Send >64KiB without a newline — the proxy must bail out. The
            // client stops reading once it sees the oversize, so the write
            // may fail once the socket is closed; ignore the result.
            let chunk = vec![b'x'; 70 * 1024];
            let _ = sock.write_all(&chunk).await;
            let _ = done_rx.await;
        });
        let discovery = test_discovery(port);
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let result = authenticate(&mut stream, &discovery).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("too large"));
        // Close the client socket so a blocked server write unblocks, then
        // let the fake host task run to completion for coverage.
        drop(stream);
        let _ = done_tx.send(());
        let _ = tokio::time::timeout(Duration::from_secs(5), server).await;
    }

    #[tokio::test]
    async fn authenticate_fails_when_host_closes_early() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            // Close immediately without replying.
            drop(sock);
        });
        let discovery = test_discovery(port);
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let result = authenticate(&mut stream, &discovery).await;
        assert!(result.is_err());
    }

    // ---------- bridge_halves ----------

    use tokio::io::{AsyncRead, AsyncWrite, DuplexStream, ReadBuf};

    /// Splits a duplex stream into the (host_read, host_write) halves that
    /// `bridge_halves` expects, returning the peer end for the test to drive.
    fn host_halves() -> (
        tokio::io::ReadHalf<DuplexStream>,
        tokio::io::WriteHalf<DuplexStream>,
        DuplexStream,
    ) {
        ensure_log();
        let (a, b) = tokio::io::duplex(4096);
        let (r, w) = tokio::io::split(a);
        (r, w, b)
    }

    /// Returns (input_stream, peer_writer) — the peer writes what "stdin" would send.
    fn input_pair() -> (DuplexStream, DuplexStream) {
        tokio::io::duplex(1024)
    }

    /// Returns (output_stream, peer_reader) — the peer reads what "stdout" would emit.
    fn output_pair() -> (DuplexStream, DuplexStream) {
        tokio::io::duplex(1024)
    }

    #[tokio::test]
    async fn bridge_forwards_host_data_and_exits_on_host_eof() {
        let (hr, hw, mut host_peer) = host_halves();
        let (input, _input_peer) = input_pair();
        let (output, mut output_peer) = output_pair();

        let bridge = tokio::spawn(bridge_halves(hr, hw, input, output));

        host_peer.write_all(b"hello host").await.unwrap();
        drop(host_peer); // host EOF

        let mut received = Vec::new();
        output_peer.read_to_end(&mut received).await.unwrap();
        assert_eq!(received, b"hello host");
        assert!(bridge.await.unwrap().is_ok());
    }

    #[tokio::test]
    async fn bridge_forwards_input_to_host_then_exits_on_input_eof() {
        let (hr, hw, mut host_peer) = host_halves();
        let (input, mut input_peer) = input_pair();
        let (output, mut output_peer) = output_pair();

        let bridge = tokio::spawn(bridge_halves(hr, hw, input, output));

        input_peer.write_all(b"ping").await.unwrap();
        let mut echoed = [0u8; 4];
        host_peer.read_exact(&mut echoed).await.unwrap();
        assert_eq!(&echoed, b"ping");

        // stdin EOF -> half-close; host sees EOF then can still reply.
        drop(input_peer);
        let mut saw_eof = Vec::new();
        host_peer.read_to_end(&mut saw_eof).await.unwrap();
        assert_eq!(saw_eof, Vec::<u8>::new());

        host_peer.write_all(b"pong").await.unwrap();
        // host_peer is dropped here -> host EOF -> bridge drains and exits.
        drop(host_peer);

        let mut received = Vec::new();
        output_peer.read_to_end(&mut received).await.unwrap();
        assert_eq!(received, b"pong");
        assert!(bridge.await.unwrap().is_ok());
    }

    #[tokio::test]
    async fn bridge_exits_promptly_on_host_eof_without_input_eof() {
        let (hr, hw, host_peer) = host_halves();
        let (input, _input_peer) = input_pair(); // stdin stays open
        let (output, _output_peer) = output_pair();

        let bridge = tokio::spawn(bridge_halves(hr, hw, input, output));
        drop(host_peer); // immediate host EOF

        let result = tokio::time::timeout(Duration::from_secs(10), bridge)
            .await
            .expect("bridge hung")
            .unwrap();
        assert!(result.is_ok());
    }

    struct FailReader;
    impl AsyncRead for FailReader {
        fn poll_read(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
            _buf: &mut ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            std::task::Poll::Ready(Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "injected read failure",
            )))
        }
    }

    struct FailWriter;
    impl AsyncWrite for FailWriter {
        fn poll_write(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
            _buf: &[u8],
        ) -> std::task::Poll<std::io::Result<usize>> {
            std::task::Poll::Ready(Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "injected write failure",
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
    async fn bridge_fails_when_input_read_fails() {
        let (hr, hw, _host_peer) = host_halves();
        let result = bridge_halves(hr, hw, FailReader, tokio::io::sink()).await;
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("proxy stdin failed")
        );
    }

    #[tokio::test]
    async fn bridge_fails_when_output_write_fails() {
        let (hr, hw, mut host_peer) = host_halves();
        let (input, _input_peer) = input_pair();

        let bridge = tokio::spawn(bridge_halves(hr, hw, input, FailWriter));
        host_peer.write_all(b"data").await.unwrap();
        drop(host_peer);

        let result = bridge.await.unwrap();
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("proxy stdout failed")
        );

        // Exercise the remaining AsyncWrite methods for coverage.
        let mut w = FailWriter;
        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        assert!(std::pin::Pin::new(&mut w).poll_flush(&mut cx).is_ready());
        assert!(std::pin::Pin::new(&mut w).poll_shutdown(&mut cx).is_ready());
    }

    // ---------- host autostart ----------

    #[test]
    fn host_command_marks_proxy_launched_host() {
        let command = host_command(Path::new("host"));
        assert!(
            command
                .get_args()
                .any(|arg| arg == std::ffi::OsStr::new(MCP_PROXY_LAUNCH_ARG)),
            "proxy-spawned host processes must carry the tray-only launch marker"
        );
    }

    #[test]
    fn host_executable_next_to_finds_companion_host() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = dir.path().join("android-mcp-proxy");
        let host = dir.path().join(HOST_EXECUTABLE_FILE_NAME);
        std::fs::write(&host, b"host").unwrap();
        assert_eq!(host_executable_next_to(&proxy), Some(host));
    }

    #[test]
    fn host_executable_next_to_missing_companion_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        let proxy = dir.path().join("android-mcp-proxy");
        assert_eq!(host_executable_next_to(&proxy), None);
    }

    #[test]
    fn host_executable_path_matches_current_exe_resolution() {
        let current = std::env::current_exe().unwrap();
        assert_eq!(host_executable_path(), host_executable_next_to(&current));
    }

    #[test]
    fn spawn_host_detached_reports_missing_executable() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing-host");
        let error = spawn_host_detached(&missing).unwrap_err();
        assert!(error.to_string().contains("failed to start MCP host"));
    }

    #[cfg(unix)]
    #[test]
    fn spawn_host_detached_launches_executable() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let host = dir.path().join("host");
        std::fs::write(&host, "#!/bin/sh\nexit 0\n").unwrap();
        let mut permissions = std::fs::metadata(&host).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&host, permissions).unwrap();
        assert!(spawn_host_detached(&host).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn spawn_host_detached_launches_executable() {
        assert!(spawn_host_detached(Path::new(r"C:\Windows\System32\whoami.exe")).is_ok());
    }

    fn write_discovery_to_path(path: &Path, port: u16) {
        let json = format!(
            r#"{{"protocolVersion":1,"pid":{},"port":{},"instanceId":"run-inst","token":"run-tok"}}"#,
            std::process::id(),
            port
        );
        std::fs::write(path, format!("{json}\n")).unwrap();
    }

    fn unused_port() -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        port
    }

    #[tokio::test(flavor = "current_thread")]
    async fn connect_or_start_host_uses_running_host_without_launching() {
        let _guard = ENV_LOCK.lock().await;
        let port = spawn_handshake_host(serde_json::json!({"ok": true})).await;
        let file = write_discovery_file(port);
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", file.path()) };
        let launched = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let launched_clone = std::sync::Arc::clone(&launched);
        let result = connect_or_start_host_with_launcher(
            None,
            move |_| {
                launched_clone.store(true, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            },
            Duration::from_millis(500),
        )
        .await;
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH") };
        assert!(result.is_ok(), "existing host should be used: {result:?}");
        assert!(!launched.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn connect_or_start_host_returns_original_error_without_companion_host() {
        let _guard = ENV_LOCK.lock().await;
        let file = write_discovery_file(unused_port());
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", file.path()) };
        let result = connect_or_start_host_with_launcher(
            None,
            |_| unreachable!("no companion host means the launcher must not run"),
            Duration::from_millis(500),
        )
        .await;
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH") };
        let error = result.unwrap_err();
        assert!(format!("{error:#}").contains("host is not running"));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn connect_or_start_host_reports_launch_failure() {
        let _guard = ENV_LOCK.lock().await;
        let file = write_discovery_file(unused_port());
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", file.path()) };
        let result = connect_or_start_host_with_launcher(
            Some(PathBuf::from("test-host")),
            |_| Err(anyhow::anyhow!("injected launch failure")),
            Duration::from_millis(500),
        )
        .await;
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH") };
        let error = result.unwrap_err();
        let error = format!("{error:#}");
        assert!(error.contains("could not start MCP host"), "{error}");
        assert!(error.contains("injected launch failure"), "{error}");
    }

    #[tokio::test(flavor = "current_thread")]
    async fn connect_or_start_host_recovers_after_launching_host() {
        let _guard = ENV_LOCK.lock().await;
        let live_port = spawn_handshake_host(serde_json::json!({"ok": true})).await;
        let file = write_discovery_file(unused_port());
        let discovery_path = file.path().to_path_buf();
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", file.path()) };
        let launched = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let launched_clone = std::sync::Arc::clone(&launched);
        let result = connect_or_start_host_with_launcher(
            Some(PathBuf::from("test-host")),
            move |_| {
                launched_clone.store(true, std::sync::atomic::Ordering::SeqCst);
                write_discovery_to_path(&discovery_path, live_port);
                Ok(())
            },
            Duration::from_secs(2),
        )
        .await;
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH") };
        assert!(result.is_ok(), "host should become ready: {result:?}");
        assert!(launched.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn connect_or_start_host_times_out_when_host_never_becomes_ready() {
        let _guard = ENV_LOCK.lock().await;
        let file = write_discovery_file(unused_port());
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", file.path()) };
        let result = connect_or_start_host_with_launcher(
            Some(PathBuf::from("test-host")),
            |_| Ok(()),
            Duration::from_millis(250),
        )
        .await;
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH") };
        let error = result.unwrap_err();
        let error = format!("{error:#}");
        assert!(error.contains("did not become ready"), "{error}");
    }

    // ---------- run() ----------

    /// Writes a discovery file pointing at `port` and returns its path.
    fn write_discovery_file(port: u16) -> NamedTempFile {
        ensure_log();
        let file = NamedTempFile::new().unwrap();
        write_discovery_to_path(file.path(), port);
        file
    }

    #[tokio::test(flavor = "current_thread")]
    async fn run_fails_when_host_is_unreachable() {
        let _guard = ENV_LOCK.lock().await;
        // Bind then drop to get a port that refuses connections.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let file = write_discovery_file(port);
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", file.path()) };
        let result = tokio::time::timeout(Duration::from_secs(15), run()).await;
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH") };
        let result = result.expect("run hung");
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("host is not running")
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn run_connects_authenticates_and_bridges_until_host_eof() {
        let _guard = ENV_LOCK.lock().await;
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = sock.read(&mut buf).await;
            let reply = serde_json::json!({
                "ok": true,
                "protocolVersion": PROTOCOL_VERSION,
                "instanceId": "run-inst",
            });
            let mut bytes = serde_json::to_vec(&reply).unwrap();
            bytes.push(b'\n');
            let _ = sock.write_all(&bytes).await;
            // Send one payload line then close — host EOF ends the bridge.
            let _ = sock.write_all(b"host-payload\n").await;
            drop(sock);
        });
        let file = write_discovery_file(port);
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::set_var("ANDROID_MCP_PROXY_DISCOVERY_PATH", file.path()) };
        let result = tokio::time::timeout(Duration::from_secs(15), run()).await;
        // SAFETY: guarded by ENV_LOCK.
        unsafe { std::env::remove_var("ANDROID_MCP_PROXY_DISCOVERY_PATH") };
        let result = result.expect("run hung");
        assert!(result.is_ok(), "run failed: {result:?}");
    }
}
