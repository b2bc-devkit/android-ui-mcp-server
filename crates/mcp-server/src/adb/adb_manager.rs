//! ADB manager — wraps `adb_client` crate for device communication.
//!
//! Replaces the TypeScript `adbClient.ts` which used `@yume-chan/adb`.
//! `adb_client` is a pure-Rust ADB protocol implementation that communicates
//! with the local ADB server over TCP (port 5037), no external `adb` binary needed.

use adb_client::ADBDeviceExt;
use adb_client::server::ADBServer;
use adb_client::server_device::ADBServerDevice;
use parking_lot::Mutex;
use std::net::{Ipv4Addr, SocketAddrV4};

const ADB_ADDR: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 5037);

/// Last reported ADB-server reachability — the 10 s health poll calls
/// `get_adb_info` constantly, so the version is only logged on state
/// transitions instead of every tick.
enum AdbVersionLog {
    Unknown,
    Up(String),
    Down,
}

static ADB_VERSION_LOG: std::sync::LazyLock<Mutex<AdbVersionLog>> =
    std::sync::LazyLock::new(|| Mutex::new(AdbVersionLog::Unknown));

/// A device known to the ADB server.
#[derive(Clone, Debug)]
pub struct AdbDevice {
    /// Device serial reported by the ADB server.
    pub serial: String,
    /// Connection state ("device", "offline", "unauthorized", ...).
    pub state: String,
    /// Product name, when reported by the device.
    pub product: Option<String>,
    /// Model name, when reported by the device.
    pub model: Option<String>,
    /// Device codename, when reported by the device.
    pub device: Option<String>,
}

/// Standard result envelope returned by most ADB methods.
#[derive(Clone, Debug)]
pub struct AdbResult {
    /// Whether the operation succeeded.
    pub success: bool,
    /// Captured stdout on success.
    pub output: Option<String>,
    /// Error message on failure.
    pub error: Option<String>,
}

impl AdbResult {
    /// Construct a successful result with captured output.
    pub fn ok(output: impl Into<String>) -> Self {
        Self {
            success: true,
            output: Some(output.into()),
            error: None,
        }
    }

    /// Construct a failed result carrying an error message.
    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            success: false,
            output: None,
            error: Some(msg.into()),
        }
    }
}

/// Take ownership of valid UTF-8 output without copying; only invalid
/// sequences pay for a lossy re-encode.
fn bytes_to_string(output: Vec<u8>) -> String {
    String::from_utf8(output).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// Clip a value for `[NET]` wire-traffic logs — shell commands can run to
/// hundreds of chars (the scrcpy server spawn line is ~300). Char-boundary
/// safe.
fn net_brief(s: &str) -> String {
    match s.char_indices().nth(80) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
}

/// Display form of an optional device serial for `[NET]` logs.
fn net_serial(serial: Option<&str>) -> &str {
    serial.unwrap_or("auto")
}

/// ADB manager — connection to the local ADB server.
pub struct AdbManager {
    server: Mutex<ADBServer>,
}

impl std::fmt::Debug for AdbManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdbManager").finish_non_exhaustive()
    }
}

impl AdbManager {
    /// Connect to the local ADB server on 127.0.0.1:5037.
    ///
    /// # Errors
    ///
    /// Currently never fails � ADBServer construction is infallible; the
    /// `Result` is kept for API symmetry.
    pub fn new() -> Result<Self, String> {
        let server = ADBServer::new(ADB_ADDR);
        Ok(Self {
            server: Mutex::new(server),
        })
    }

    /// Detect whether the ADB server is running and return its version.
    /// Returns `(installed, version_string, path)` where `path` is always
    /// `None` (the pure-Rust `adb_client` crate talks to the ADB server
    /// over TCP; there is no external `adb` binary path).
    pub fn get_adb_info(&self) -> (bool, Option<String>, Option<String>) {
        let mut server = self.server.lock();
        match server.version() {
            Ok(v) => {
                let version = format!("{v}");
                let mut state = ADB_VERSION_LOG.lock();
                if !matches!(&*state, AdbVersionLog::Up(s) if *s == version) {
                    log::info!("[ADB] server version: {version}");
                    *state = AdbVersionLog::Up(version.clone());
                }
                drop(state);
                (true, Some(version), None)
            }
            Err(e) => {
                let mut state = ADB_VERSION_LOG.lock();
                if matches!(&*state, AdbVersionLog::Down) {
                    log::trace!("[ADB] get_adb_info: version() still failing: {e}");
                } else {
                    log::warn!("[ADB] get_adb_info: version() failed: {e}");
                    *state = AdbVersionLog::Down;
                }
                drop(state);
                (false, None, None)
            }
        }
    }

    /// List all connected devices with extended metadata.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the ADB server device-list query fails.
    pub fn list_devices(&self) -> Result<Vec<AdbDevice>, String> {
        let mut server = self.server.lock();
        let start = std::time::Instant::now();
        let devices = match server.devices_long() {
            Ok(devices) => {
                log::trace!(
                    "[NET] adb devices_long → {} device(s) ({:?})",
                    devices.len(),
                    start.elapsed()
                );
                devices
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb devices_long → failed: {e} ({:?})",
                    start.elapsed()
                );
                return Err(format!("list_devices: {e}"));
            }
        };
        drop(server);

        Ok(devices
            .into_iter()
            .map(|d| AdbDevice {
                serial: d.identifier,
                state: format!("{:?}", d.state).to_lowercase(),
                product: if d.product.is_empty() {
                    None
                } else {
                    Some(d.product)
                },
                model: if d.model.is_empty() {
                    None
                } else {
                    Some(d.model)
                },
                device: if d.device.is_empty() {
                    None
                } else {
                    Some(d.device)
                },
            })
            .collect())
    }

    /// Create an ADBServerDevice for a specific serial (or autodetect if None).
    fn make_device(serial: Option<&str>) -> ADBServerDevice {
        serial.map_or_else(
            || ADBServerDevice::autodetect(Some(ADB_ADDR)),
            |s| ADBServerDevice::new(s.to_string(), Some(ADB_ADDR)),
        )
    }

    /// Execute a shell command on the specified device (or first available).
    pub fn shell(&self, serial: Option<&str>, command: &str) -> AdbResult {
        let mut device = Self::make_device(serial);

        let mut output = Vec::new();
        let output_ref: &mut dyn std::io::Write = &mut output;
        let start = std::time::Instant::now();
        match device.shell_command(&command, Some(output_ref), None) {
            Ok(_) => {
                log::trace!(
                    "[NET] adb shell {} {:?} → ok ({}B, {:?})",
                    net_serial(serial),
                    net_brief(command),
                    output.len(),
                    start.elapsed()
                );
                AdbResult::ok(bytes_to_string(output))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb shell {} {:?} → failed: {e} ({:?})",
                    net_serial(serial),
                    net_brief(command),
                    start.elapsed()
                );
                AdbResult::err(format!("shell: {e}"))
            }
        }
    }

    /// Execute a shell command and return its raw stdout bytes.
    ///
    /// Binary-safe on devices supporting the shell v2 protocol (no PTY, so
    /// no LF to CRLF translation); callers must validate the payload.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the shell command fails on the device or the
    /// device is unreachable.
    pub fn shell_bytes(&self, serial: Option<&str>, command: &str) -> Result<Vec<u8>, String> {
        let mut device = Self::make_device(serial);
        let mut output = Vec::new();
        let output_ref: &mut dyn std::io::Write = &mut output;
        let start = std::time::Instant::now();
        match device.shell_command(&command, Some(output_ref), None) {
            Ok(_) => {
                log::trace!(
                    "[NET] adb shell {} {:?} → ok ({}B, {:?})",
                    net_serial(serial),
                    net_brief(command),
                    output.len(),
                    start.elapsed()
                );
                Ok(output)
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb shell {} {:?} → failed: {e} ({:?})",
                    net_serial(serial),
                    net_brief(command),
                    start.elapsed()
                );
                Err(format!("shell: {e}"))
            }
        }
    }

    /// Push a file to the device.
    pub fn push(&self, serial: Option<&str>, local_path: &str, remote_path: &str) -> AdbResult {
        let mut device = Self::make_device(serial);

        let mut file = match std::fs::File::open(local_path) {
            Ok(f) => f,
            Err(e) => return AdbResult::err(format!("Failed to open local file: {e}")),
        };

        let file_ref: &mut dyn std::io::Read = &mut file;
        let start = std::time::Instant::now();
        match device.push(file_ref, remote_path) {
            Ok(()) => {
                log::trace!(
                    "[NET] adb push {} {local_path} → {remote_path} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::ok(format!("Pushed {local_path} → {remote_path}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb push {} {local_path} → failed: {e} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::err(format!("push: {e}"))
            }
        }
    }

    /// Pull a file from the device.
    pub fn pull(&self, serial: Option<&str>, remote_path: &str, local_path: &str) -> AdbResult {
        let mut device = Self::make_device(serial);

        let mut file = match std::fs::File::create(local_path) {
            Ok(f) => f,
            Err(e) => return AdbResult::err(format!("Failed to create local file: {e}")),
        };

        let file_ref: &mut dyn std::io::Write = &mut file;
        let start = std::time::Instant::now();
        match device.pull(&remote_path, file_ref) {
            Ok(()) => {
                log::trace!(
                    "[NET] adb pull {} {remote_path} → {local_path} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::ok(format!("Pulled {remote_path} → {local_path}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb pull {} {remote_path} → failed: {e} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::err(format!("pull: {e}"))
            }
        }
    }

    /// Grab the device framebuffer through the ADB server's `framebuffer:`
    /// service — one round-trip, no temp files on device or host. Fails on
    /// devices/builds whose framebuffer format `adb_client` can't decode
    /// (e.g. 16/24 bpp), so callers should keep a `screencap` fallback.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the framebuffer service fails or the device
    /// framebuffer format cannot be decoded.
    pub fn framebuffer(&self, serial: Option<&str>) -> Result<image::RgbaImage, String> {
        let mut device = Self::make_device(serial);
        ADBDeviceExt::framebuffer_inner(&mut device).map_err(|e| format!("framebuffer: {e}"))
    }

    /// Install an APK on the device.
    pub fn install(&self, serial: Option<&str>, apk_path: &str) -> AdbResult {
        let mut device = Self::make_device(serial);

        match device.install(apk_path, None) {
            Ok(()) => AdbResult::ok(format!("Installed {apk_path}")),
            Err(e) => AdbResult::err(format!("install: {e}")),
        }
    }

    /// Uninstall an app from the device.
    pub fn uninstall(&self, serial: Option<&str>, package: &str) -> AdbResult {
        let mut device = Self::make_device(serial);

        match device.uninstall(package, None) {
            Ok(()) => AdbResult::ok(format!("Uninstalled {package}")),
            Err(e) => AdbResult::err(format!("uninstall: {e}")),
        }
    }

    /// Forward a local port to a device port.
    pub fn forward_port(&self, serial: Option<&str>, local: &str, remote: &str) -> AdbResult {
        let mut device = Self::make_device(serial);

        let start = std::time::Instant::now();
        match device.forward(remote.to_string(), local.to_string()) {
            Ok(()) => {
                log::trace!(
                    "[NET] adb forward {} {local} → {remote} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::ok(format!("Forwarded {local} → {remote}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb forward {} {local} → {remote} failed: {e} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::err(format!("forward: {e}"))
            }
        }
    }

    /// Remove a previously applied forward rule by its local endpoint
    /// (`adb forward --remove <local>`).
    pub fn forward_remove(&self, serial: Option<&str>, local: &str) -> AdbResult {
        let mut device = Self::make_device(serial);

        let start = std::time::Instant::now();
        match device.forward_remove(local.to_string()) {
            Ok(()) => {
                log::trace!(
                    "[NET] adb forward --remove {} {local} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::ok(format!("Removed forward {local}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb forward --remove {} {local} failed: {e} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::err(format!("forward_remove: {e}"))
            }
        }
    }

    /// Reverse forward — device port to local port.
    pub fn reverse_port(&self, serial: Option<&str>, remote: &str, local: &str) -> AdbResult {
        let mut device = Self::make_device(serial);

        let start = std::time::Instant::now();
        match device.reverse(remote.to_string(), local.to_string()) {
            Ok(()) => {
                log::trace!(
                    "[NET] adb reverse {} {remote} → {local} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::ok(format!("Reverse {remote} → {local}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb reverse {} {remote} → {local} failed: {e} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::err(format!("reverse: {e}"))
            }
        }
    }

    /// Remove a previously applied reverse rule by its remote endpoint
    /// (`adb reverse --remove <remote>`).
    ///
    /// `reverse` is a HOST-side adb command (handled by the ADB server), so it
    /// must go through `adb_client`'s `reverse_remove`, not `shell()` —
    /// `shell()` would run `reverse` as a command *on the device*, where it
    /// does not exist.
    pub fn reverse_remove(&self, serial: Option<&str>, remote: &str) -> AdbResult {
        let mut device = Self::make_device(serial);

        let start = std::time::Instant::now();
        match device.reverse_remove(remote.to_string()) {
            Ok(()) => {
                log::trace!(
                    "[NET] adb reverse --remove {} {remote} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::ok(format!("Removed reverse {remote}"))
            }
            Err(e) => {
                log::trace!(
                    "[NET] adb reverse --remove {} {remote} failed: {e} ({:?})",
                    net_serial(serial),
                    start.elapsed()
                );
                AdbResult::err(format!("reverse_remove: {e}"))
            }
        }
    }

    /// Connect to a device over WiFi.
    pub fn remote_connect(&self, host: &str, port: u16) -> AdbResult {
        // Validate host — only allow IPv4 characters (digits, dots, dashes)
        if !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            return AdbResult::err(format!("Invalid host: {host}"));
        }
        // `adb connect` is a HOST command (sent to the ADB server, not a
        // device). Using shell() would run "connect" on a device which is
        // wrong. Use adb_client's ADBServer::connect_device API instead.
        let ip: std::net::Ipv4Addr = match host.parse() {
            Ok(ip) => ip,
            Err(_) => {
                return AdbResult::err(format!(
                    "Invalid IPv4 address: {host} (DNS hostnames and IPv6 are not supported by adb_client; use an IPv4 address)"
                ));
            }
        };
        let addr = std::net::SocketAddrV4::new(ip, port);
        let mut server = self.server.lock();
        match server.connect_device(addr) {
            Ok(()) => AdbResult::ok(format!("Connected to {host}:{port}")),
            Err(e) => AdbResult::err(format!("connect: {e}")),
        }
    }

    /// Disconnect from a WiFi device.
    pub fn remote_disconnect(&self, host: &str, port: u16) -> AdbResult {
        // Validate host — only allow IPv4 characters (digits, dots, dashes)
        if !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            return AdbResult::err(format!("Invalid host: {host}"));
        }
        // `adb disconnect` is a HOST command (sent to the ADB server, not a
        // device). Use adb_client's ADBServer::disconnect_device API.
        let ip: std::net::Ipv4Addr = match host.parse() {
            Ok(ip) => ip,
            Err(_) => {
                return AdbResult::err(format!(
                    "Invalid IPv4 address: {host} (DNS hostnames and IPv6 are not supported by adb_client; use an IPv4 address)"
                ));
            }
        };
        let addr = std::net::SocketAddrV4::new(ip, port);
        let mut server = self.server.lock();
        match server.disconnect_device(addr) {
            Ok(()) => AdbResult::ok(format!("Disconnected from {host}:{port}")),
            Err(e) => AdbResult::err(format!("disconnect: {e}")),
        }
    }

    /// Pair with a wireless debugging endpoint.
    pub fn pair(&self, host: &str, port: u16, code: &str) -> AdbResult {
        if !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            return AdbResult::err(format!("Invalid host: {host}"));
        }
        let ip: std::net::Ipv4Addr = match host.parse() {
            Ok(ip) => ip,
            Err(_) => {
                return AdbResult::err(format!(
                    "Invalid IPv4 address: {host} (DNS hostnames and IPv6 are not supported by adb_client; use an IPv4 address)"
                ));
            }
        };
        let addr = std::net::SocketAddrV4::new(ip, port);
        let mut server = self.server.lock();
        match server.pair(addr, code.to_string()) {
            Ok(()) => AdbResult::ok(format!("Paired with {host}:{port}")),
            Err(e) => AdbResult::err(format!("pair: {e}")),
        }
    }

    /// Reconnect offline (TCP) devices.
    pub fn reconnect_offline(&self) -> AdbResult {
        let mut server = self.server.lock();
        match server.reconnect_offline() {
            Ok(()) => AdbResult::ok("Reconnected offline devices"),
            Err(e) => AdbResult::err(format!("reconnect: {e}")),
        }
    }

    /// Ask the local ADB server to quit.
    pub fn kill_server(&self) -> AdbResult {
        log::info!("[ADB] kill_server() called");
        let mut server = self.server.lock();
        match server.kill() {
            Ok(()) => {
                log::info!("[ADB] ADB server killed successfully");
                AdbResult::ok("ADB server killed")
            }
            Err(e) => {
                log::warn!("[ADB] kill_server failed: {e}");
                AdbResult::err(format!("kill: {e}"))
            }
        }
    }

    /// Start a local ADB server (launches the adb binary if an external one exists).
    /// After starting, verifies the server is reachable by querying its version.
    pub fn start_server(&self, adb_path: Option<&std::path::Path>) -> AdbResult {
        log::info!("[ADB] start_server(adb_path={adb_path:?})");
        let envs = std::collections::HashMap::<String, String>::new();
        let path: Option<String> = adb_path.map(|p| p.to_string_lossy().into_owned());
        ADBServer::start(&envs, &path);
        // Verify the server actually started — ADBServer::start is fire-and-forget
        // and logs errors internally without returning a result.
        if let (true, Some(version), _) = self.get_adb_info() {
            log::info!("[ADB] ADB server started successfully ({version})");
            AdbResult::ok(format!("ADB server started ({version})"))
        } else {
            log::warn!("[ADB] ADB server failed to start — check ANDROID_HOME and adb binary");
            AdbResult::err("ADB server failed to start — check ANDROID_HOME and adb binary")
        }
    }

    /// Get a global instance (lazy static).
    ///
    /// # Errors
    ///
    /// Currently never fails � mirrors `Self::new`; the `Result` is
    /// kept for API symmetry.
    pub fn global() -> Result<Self, String> {
        Self::new()
    }
}

/// Validate that a string is a safe Android package name or similar identifier.
///
/// Only allows alphanumeric + dot + underscore to prevent command injection
/// when the value is interpolated into an `adb shell` command.
///
/// # Errors
///
/// Returns `Err` if the name is empty or contains characters other
/// than alphanumerics, dots, and underscores.
pub fn validate_package_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Package name is empty".to_string());
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
    {
        return Err(format!(
            "Invalid package name: {name} (only alphanumeric, dot, and underscore allowed)"
        ));
    }
    Ok(())
}
