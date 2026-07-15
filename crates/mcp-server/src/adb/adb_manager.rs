//! ADB manager — wraps `adb_client` crate for device communication.
//!
//! Replaces the TypeScript `adbClient.ts` which used `@yume-chan/adb`.
//! `adb_client` is a pure-Rust ADB protocol implementation that communicates
//! with the local ADB server over TCP (port 5037), no external `adb` binary needed.

use adb_client::server::{ADBServer, DeviceShort};
use adb_client::server_device::ADBServerDevice;
use adb_client::ADBDeviceExt;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::Mutex;

const ADB_ADDR: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 5037);

/// A device known to the ADB server.
#[derive(Clone, Debug)]
pub struct AdbDevice {
    pub serial: String,
    pub state: String,
    pub product: Option<String>,
    pub model: Option<String>,
    pub device: Option<String>,
}

/// Standard result envelope returned by most ADB methods.
#[derive(Clone, Debug)]
pub struct AdbResult {
    pub success: bool,
    pub output: Option<String>,
    pub error: Option<String>,
}

impl AdbResult {
    pub fn ok(output: impl Into<String>) -> Self {
        Self {
            success: true,
            output: Some(output.into()),
            error: None,
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            success: false,
            output: None,
            error: Some(msg.into()),
        }
    }
}

/// ADB manager — connection to the local ADB server.
pub struct AdbManager {
    server: Mutex<ADBServer>,
}

impl AdbManager {
    /// Connect to the local ADB server on 127.0.0.1:5037.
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
        let Ok(mut server) = self.server.lock() else {
            return (false, None, None);
        };
        server
            .version()
            .map_or((false, None, None), |v| (true, Some(format!("{v}")), None))
    }

    /// List all connected devices.
    pub fn list_devices(&self) -> Result<Vec<AdbDevice>, String> {
        let devices: Vec<DeviceShort> = {
            let mut server = self.server.lock().map_err(|e| format!("Lock error: {e}"))?;
            server.devices().map_err(|e| format!("list_devices: {e}"))?
        };

        Ok(devices
            .into_iter()
            .map(|d| AdbDevice {
                serial: d.identifier,
                state: format!("{:?}", d.state).to_lowercase(),
                product: None,
                model: None,
                device: None,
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
        match device.shell_command(&command, Some(output_ref), None) {
            Ok(_) => {
                let text = String::from_utf8_lossy(&output).to_string();
                AdbResult::ok(text)
            }
            Err(e) => AdbResult::err(format!("shell: {e}")),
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
        match device.push(file_ref, remote_path) {
            Ok(()) => AdbResult::ok(format!("Pushed {local_path} → {remote_path}")),
            Err(e) => AdbResult::err(format!("push: {e}")),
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
        match device.pull(&remote_path, file_ref) {
            Ok(()) => AdbResult::ok(format!("Pulled {remote_path} → {local_path}")),
            Err(e) => AdbResult::err(format!("pull: {e}")),
        }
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

        match device.forward(remote.to_string(), local.to_string()) {
            Ok(()) => AdbResult::ok(format!("Forwarded {local} → {remote}")),
            Err(e) => AdbResult::err(format!("forward: {e}")),
        }
    }

    /// Reverse forward — device port to local port.
    pub fn reverse_port(&self, serial: Option<&str>, remote: &str, local: &str) -> AdbResult {
        let mut device = Self::make_device(serial);

        match device.reverse(remote.to_string(), local.to_string()) {
            Ok(()) => AdbResult::ok(format!("Reverse {remote} → {local}")),
            Err(e) => AdbResult::err(format!("reverse: {e}")),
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
        let mut server = match self.server.lock() {
            Ok(s) => s,
            Err(e) => return AdbResult::err(format!("Lock error: {e}")),
        };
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
        let mut server = match self.server.lock() {
            Ok(s) => s,
            Err(e) => return AdbResult::err(format!("Lock error: {e}")),
        };
        match server.disconnect_device(addr) {
            Ok(()) => AdbResult::ok(format!("Disconnected from {host}:{port}")),
            Err(e) => AdbResult::err(format!("disconnect: {e}")),
        }
    }

    /// Get a global instance (lazy static).
    pub fn global() -> Result<Self, String> {
        Self::new()
    }
}

/// Validate that a string is a safe Android package name or similar identifier.
///
/// Only allows alphanumeric + dot + underscore to prevent command injection
/// when the value is interpolated into an `adb shell` command.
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
