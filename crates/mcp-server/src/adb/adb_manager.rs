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

/// Test-only hook consulted by [`AdbManager::new`]: `Some((skip, action))`
/// lets `skip` constructions succeed before `action` applies once, then the
/// hook disarms itself. `AdbManager::new` is infallible in production, so the
/// `Err` arms at every call site are unreachable without this seam.
///
/// Tests must arm the hook immediately before the call they want to fail and
/// must hold `testutil::fake_adb_lock` (i.e. own a `FakeAdb` or the guard
/// directly) so no concurrent `new()` can consume the hook.
#[cfg(test)]
#[derive(Clone, Copy)]
enum NewHook {
    /// Return `Err` from `new()`.
    Fail,
    /// Panic inside `new()` (exercises `spawn_blocking` join-error paths).
    Panic,
}

#[cfg(test)]
static ADB_NEW_HOOK: parking_lot::Mutex<Option<(usize, NewHook)>> = parking_lot::Mutex::new(None);

#[cfg(test)]
fn injected_new_panic() -> ! {
    panic!("test-injected AdbManager::new panic");
}

#[cfg(test)]
fn arm_new_hook(skip: usize, hook: NewHook) {
    *ADB_NEW_HOOK.lock() = Some((skip, hook));
}

/// Let the next [`AdbManager::new`] call fail.
#[cfg(test)]
pub(crate) fn adb_new_fail_next() {
    arm_new_hook(0, NewHook::Fail);
}

/// Let `skip` [`AdbManager::new`] calls succeed, then fail the next one.
#[cfg(test)]
pub(crate) fn adb_new_fail_after(skip: usize) {
    arm_new_hook(skip, NewHook::Fail);
}

/// Let `skip` [`AdbManager::new`] calls succeed, then panic on the next one.
#[cfg(test)]
pub(crate) fn adb_new_panic_after(skip: usize) {
    arm_new_hook(skip, NewHook::Panic);
}

/// Disarm the [`AdbManager::new`] hook (test cleanup after a panicking path).
#[cfg(test)]
pub(crate) fn adb_new_hook_clear() {
    *ADB_NEW_HOOK.lock() = None;
}

/// Test-only override for [`AdbManager::shell`]'s return value: when armed,
/// the next `shell()` call *for the same device serial* returns it verbatim.
/// `AdbResult::ok` never carries an error in production, so results like
/// `success: true` + `error: Some` (surfaced by tools as a `warning`) are
/// unreachable without this seam. The `usize` is a skip count: `skip`
/// matching shell calls pass through to the real implementation before the
/// override fires once, then disarms. The serial key keeps a concurrently
/// running test from consuming an override armed by another test.
#[cfg(test)]
static SHELL_RESULT_OVERRIDE: parking_lot::Mutex<Option<(usize, String, AdbResult)>> =
    parking_lot::Mutex::new(None);

/// Arm the [`AdbManager::shell`] result override for the next `shell()` call
/// on `serial`.
#[cfg(test)]
pub(crate) fn adb_shell_result_next(serial: &str, result: AdbResult) {
    adb_shell_result_after(serial, 0, result);
}

/// Arm the [`AdbManager::shell`] result override so it fires on the
/// `skip + 1`-th `shell()` call on `serial` (earlier calls for that serial
/// hit the real implementation).
#[cfg(test)]
pub(crate) fn adb_shell_result_after(serial: &str, skip: usize, result: AdbResult) {
    *SHELL_RESULT_OVERRIDE.lock() = Some((skip, serial.to_string(), result));
}

/// Test-only: panic inside the next [`AdbManager::shell`] call. Tools that
/// build their `UiAutomatorBridge`/`AdbManager` *outside* a `spawn_blocking`
/// closure cannot reach [`adb_new_panic_after`] inside it — this seam panics
/// on the first shell call the blocking closure makes instead, exercising
/// the same `JoinError` arms.
#[cfg(test)]
static SHELL_PANIC_NEXT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Arm the [`AdbManager::shell`] panic for the next call.
#[cfg(test)]
pub(crate) fn adb_shell_panic_next() {
    SHELL_PANIC_NEXT.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Disarm the [`AdbManager::shell`] panic (test cleanup).
#[cfg(test)]
pub(crate) fn adb_shell_panic_clear() {
    SHELL_PANIC_NEXT.store(false, std::sync::atomic::Ordering::SeqCst);
}

/// Test-only override for [`AdbManager::pull`]'s return value: when armed, the
/// next `pull()` call *for the same device serial* returns it verbatim
/// *before* `File::create` runs, so a `success: true` result leaves no local
/// file for the caller to read. This exercises error arms (e.g. `fs::read`
/// failure, `error: None` fallbacks) that the real pull path cannot reach.
/// The serial key keeps a concurrently running test from consuming an
/// override armed by another test.
#[cfg(test)]
static PULL_RESULT_OVERRIDE: parking_lot::Mutex<Option<(String, AdbResult)>> =
    parking_lot::Mutex::new(None);

/// Arm the [`AdbManager::pull`] result override for the next `pull()` call on
/// `serial`.
#[cfg(test)]
pub(crate) fn adb_pull_result_next(serial: &str, result: AdbResult) {
    *PULL_RESULT_OVERRIDE.lock() = Some((serial.to_string(), result));
}

/// Resolve the ADB server address.
///
/// Resolution order:
/// 1. Test override installed by `testutil::FakeAdb` (cfg test / `test-util`).
/// 2. `ANDROID_MCP_ADB_PORT` env var — lets users point at an adb server on a
///    non-standard port (equivalent to `adb -P <port>`).
/// 3. Default `127.0.0.1:5037` — except in test builds, where the default is
///    a dead port: a stray call that escaped `FakeAdb` isolation must fail
///    fast instead of reaching a real adb server on the developer's machine
///    (and hanging on real device I/O). Same convention as
///    `diagnostics::device_watcher_adb_addr`.
fn adb_server_addr() -> SocketAddrV4 {
    #[cfg(any(test, feature = "test-util"))]
    if let Some(addr) = crate::testutil::adb_addr_override() {
        return addr;
    }
    if let Ok(port) = std::env::var("ANDROID_MCP_ADB_PORT")
        && let Ok(port) = port.parse::<u16>()
        && port != 0
    {
        return SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    }
    if cfg!(any(test, feature = "test-util")) {
        SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1)
    } else {
        ADB_ADDR
    }
}

/// Resolve the `adb` binary path.
///
/// GUI apps on macOS inherit a minimal launchd `PATH`
/// (`/usr/bin:/bin:/usr/sbin:/sbin`), so `adb` under
/// `~/Library/Android/sdk/platform-tools` is invisible to both `which`
/// and `Command::new("adb")` — the SDK fallback is what lets `adb
/// start-server` and direct `adb` invocations (`emu avd name`,
/// `emu kill`, …) work when the app is launched from Finder or Dock.
///
/// Order: `adb` on `PATH` first (respects an explicit user setup), then
/// `<sdk-root>/platform-tools/adb` for each SDK root candidate.
///
/// Returns `None` when no adb binary exists anywhere.
pub(crate) fn adb_binary_path() -> Option<std::path::PathBuf> {
    if let Ok(path) = which::which("adb") {
        return Some(path);
    }
    let sdk = crate::emulator::sdk_root()?;
    #[cfg(windows)]
    let exe = "adb.exe";
    #[cfg(not(windows))]
    let exe = "adb";
    let candidate = sdk.join("platform-tools").join(exe);
    candidate.is_file().then_some(candidate)
}

/// `adb_path` argument for [`ADBServer::new_from_path`].
///
/// `adb_client`'s `ADBServer::connect` spawns `adb start-server` on every
/// server command whenever the address is loopback. Test builds point at
/// a guaranteed-missing binary so the spawn fails instantly and tests
/// stay fast and offline (same trick `AdbManager::new` used inline
/// before); production resolves the real binary — `adb` on `PATH`, else
/// the SDK `platform-tools` copy — so the spawn succeeds instead of
/// logging `error while starting adb server: No such file or directory`
/// on every poll, and can actually auto-start a stopped server.
pub(crate) fn adb_server_adb_path() -> Option<String> {
    #[cfg(test)]
    let path = Some(
        std::env::temp_dir()
            .join("android-ui-mcp-no-such-adb-binary")
            .to_string_lossy()
            .into_owned(),
    );
    #[cfg(not(test))]
    let path = adb_binary_path().map(|p| p.to_string_lossy().into_owned());
    path
}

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

/// `Some` when `adb devices -l` actually reported the field — adb_client
/// fills absent values with the sentinel "Unk", so metadata-less devices
/// (offline, booting) must map to `None` for label fallback to kick in.
fn reported(s: String) -> Option<String> {
    if s.is_empty() || s == "Unk" {
        None
    } else {
        Some(s)
    }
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
        #[cfg(test)]
        {
            // Confine the guard to this block so it drops before the action
            // runs (significant_drop_tightening).
            let pending = {
                let mut hook = ADB_NEW_HOOK.lock();
                match *hook {
                    Some((0, action)) => {
                        *hook = None;
                        Some(action)
                    }
                    Some((skip, action)) => {
                        *hook = Some((skip - 1, action));
                        None
                    }
                    None => None,
                }
            };
            if let Some(action) = pending {
                match action {
                    NewHook::Fail => {
                        return Err("test-injected AdbManager::new failure".to_string());
                    }
                    NewHook::Panic => injected_new_panic(),
                }
            }
        }
        // `adb_client`'s `ADBServer::connect` runs `adb start-server` (a real
        // subprocess, ~0.5–1.2 s) on every call whenever the server address is
        // loopback — which it always is for `FakeAdb`/dead-port tests.
        // `adb_server_adb_path` keeps tests fast and offline while production
        // resolves the real binary (PATH, then SDK platform-tools).
        let server = ADBServer::new_from_path(adb_server_addr(), adb_server_adb_path());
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
                product: reported(d.product),
                model: reported(d.model),
                device: reported(d.device),
            })
            .collect())
    }

    /// Create an ADBServerDevice for a specific serial (or autodetect if None).
    fn make_device(serial: Option<&str>) -> ADBServerDevice {
        serial.map_or_else(
            || ADBServerDevice::autodetect(Some(adb_server_addr())),
            |s| ADBServerDevice::new(s.to_string(), Some(adb_server_addr())),
        )
    }

    /// Execute a shell command on the specified device (or first available).
    ///
    /// # Panics
    ///
    /// In test builds only, panics when the `SHELL_PANIC_NEXT` test hook is
    /// armed — used to exercise panic propagation in callers.
    pub fn shell(&self, serial: Option<&str>, command: &str) -> AdbResult {
        #[cfg(test)]
        {
            assert!(
                !SHELL_PANIC_NEXT.swap(false, std::sync::atomic::Ordering::SeqCst),
                "test-injected AdbManager::shell panic"
            );
            let mut override_slot = SHELL_RESULT_OVERRIDE.lock();
            if let Some((skip, want, result)) = override_slot.take() {
                if want.as_str() == serial.unwrap_or_default() {
                    if skip == 0 {
                        return result;
                    }
                    *override_slot = Some((skip - 1, want, result));
                } else {
                    *override_slot = Some((skip, want, result));
                }
            }
        }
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
        #[cfg(test)]
        {
            let mut override_slot = PULL_RESULT_OVERRIDE.lock();
            if let Some((want, result)) = override_slot.take() {
                if want.as_str() == serial.unwrap_or_default() {
                    return result;
                }
                *override_slot = Some((want, result));
            }
        }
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
        // `adb_path: None` resolves like `AdbManager::new` — real binary in
        // production, guaranteed-missing one under `cfg(test)`.
        let path: Option<String> = adb_path
            .map(|p| p.to_string_lossy().into_owned())
            .or_else(adb_server_adb_path);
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

#[cfg(test)]
mod tests {
    #![allow(
        clippy::significant_drop_tightening,
        reason = "FakeAdb/EnvGuard/fake_adb_lock are RAII guards that must stay alive for the whole test"
    )]
    use super::*;
    use crate::testutil::{EnvGuard, FakeAdb, FakeDevice, ShellReply};
    use std::net::{Ipv4Addr, SocketAddrV4};

    /// Points `adb_server_addr()` at a port nothing listens on, for tests
    /// that need every ADB operation to fail at connect time. Holds the
    /// process-wide fake-ADB lock so no `FakeAdb` can be alive concurrently
    /// (which would win the address-override precedence).
    struct DeadAdb {
        _lock: std::sync::MutexGuard<'static, ()>,
    }

    impl DeadAdb {
        fn new() -> Self {
            let lock = crate::testutil::fake_adb_lock();
            crate::testutil::set_adb_addr_override(Some(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1)));
            Self { _lock: lock }
        }
    }

    impl Drop for DeadAdb {
        fn drop(&mut self) {
            crate::testutil::set_adb_addr_override(None);
        }
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        // Keep `name` (and any extension it carries) at the END of the file
        // name — `install` rejects APKs whose path does not end in `.apk`.
        std::env::temp_dir().join(format!("adb_mgr_test_{}_{}", uuid::Uuid::new_v4(), name))
    }

    #[test]
    fn addr_override_wins() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        assert_eq!(adb_server_addr(), fake.addr());
    }

    #[test]
    fn addr_env_port_and_default() {
        // EnvGuard before fake_adb_lock — canonical test-lock order is
        // ENV -> FAKE (see testutil); the reverse order can deadlock
        // against emulator tests that hold ENV while waiting on FAKE.
        let mut env = EnvGuard::new();
        // Holding the fake-ADB lock guarantees no FakeAdb override is active.
        let _lock = crate::testutil::fake_adb_lock();
        env.set("ANDROID_MCP_ADB_PORT", "59999");
        assert_eq!(
            adb_server_addr(),
            SocketAddrV4::new(Ipv4Addr::LOCALHOST, 59999)
        );
        // Test builds fall back to a dead port instead of the real default
        // so nothing can reach a live adb server on this machine.
        let test_default = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1);
        env.set("ANDROID_MCP_ADB_PORT", "not-a-port");
        assert_eq!(adb_server_addr(), test_default);
        env.set("ANDROID_MCP_ADB_PORT", "0");
        assert_eq!(adb_server_addr(), test_default);
        env.remove("ANDROID_MCP_ADB_PORT");
        assert_eq!(adb_server_addr(), test_default);
    }

    #[test]
    fn result_helpers_and_string_utils() {
        let ok = AdbResult::ok("out");
        assert!(ok.success);
        assert_eq!(ok.output.as_deref(), Some("out"));
        assert!(ok.error.is_none());
        let err = AdbResult::err("bad");
        assert!(!err.success);
        assert!(err.output.is_none());
        assert_eq!(err.error.as_deref(), Some("bad"));

        assert_eq!(bytes_to_string(b"hello".to_vec()), "hello");
        assert!(bytes_to_string(vec![0x66, 0x80, 0x6f]).contains('\u{FFFD}'));

        assert_eq!(net_brief("short"), "short");
        let long = "x".repeat(120);
        let brief = net_brief(&long);
        assert!(brief.ends_with('…'));
        assert!(brief.chars().count() < long.chars().count());

        assert_eq!(net_serial(Some("emu")), "emu");
        assert_eq!(net_serial(None), "auto");

        assert!(reported("Unk".to_string()).is_none());
        assert!(reported(String::new()).is_none());
        assert_eq!(reported("pixel".to_string()), Some("pixel".to_string()));
    }

    #[test]
    fn manager_new_debug_global_and_fail_hook() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();
        assert!(format!("{mgr:?}").contains("AdbManager"));
        let global = AdbManager::global().unwrap();
        assert!(format!("{global:?}").contains("AdbManager"));

        adb_new_fail_next();
        let err = AdbManager::new().unwrap_err();
        assert!(err.contains("test-injected"));
        adb_new_hook_clear();
        // Hook disarmed — construction succeeds again.
        assert!(AdbManager::new().is_ok());

        // fail_after: `skip` constructions succeed, then the next fails.
        adb_new_fail_after(1);
        assert!(AdbManager::new().is_ok());
        let err = AdbManager::new().unwrap_err();
        assert!(err.contains("test-injected"));
        adb_new_hook_clear();
        assert!(AdbManager::new().is_ok());
    }

    #[test]
    fn get_adb_info_up_then_version_failures() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();
        let (up, ver, path) = mgr.get_adb_info();
        assert!(up);
        assert!(ver.is_some());
        assert!(path.is_none());

        fake.fail_version();
        // First failure transitions the log state to Down …
        let (up, ver, _) = mgr.get_adb_info();
        assert!(!up);
        assert!(ver.is_none());
        // … second failure takes the already-Down branch.
        let (up, _, _) = mgr.get_adb_info();
        assert!(!up);
    }

    #[test]
    fn list_devices_mixed_states() {
        let _fake = FakeAdb::start_with(vec![
            FakeDevice::ready("emu-1"),
            FakeDevice {
                serial: "meta-less".to_string(),
                state: "device".to_string(),
                product: None,
                model: None,
                device_codename: None,
                transport_id: 0,
            },
            FakeDevice {
                serial: "off-1".to_string(),
                state: "offline".to_string(),
                product: None,
                model: None,
                device_codename: None,
                transport_id: 0,
            },
        ]);
        let mgr = AdbManager::new().unwrap();
        let devices = mgr.list_devices().unwrap();
        assert_eq!(devices.len(), 3);
        assert_eq!(devices[0].serial, "emu-1");
        assert_eq!(devices[0].state, "device");
        assert_eq!(devices[0].product.as_deref(), Some("sdk_gphone64_arm64"));
        assert_eq!(devices[0].model.as_deref(), Some("sdk_gphone64_arm64"));
        assert_eq!(devices[0].device.as_deref(), Some("emu64a"));
        // Metadata reported as "Unk" by adb maps to None.
        assert!(devices[1].product.is_none());
        assert!(devices[1].model.is_none());
        assert!(devices[1].device.is_none());
        assert_eq!(devices[2].state, "offline");
        assert!(devices[2].product.is_none());
    }

    #[test]
    fn list_devices_error_when_unreachable() {
        let dead = DeadAdb::new();
        let mgr = AdbManager::new().unwrap();
        let err = mgr.list_devices().unwrap_err();
        assert!(err.starts_with("list_devices:"), "{err}");
        drop(dead);
    }

    #[test]
    fn shell_ok_err_and_serial_variants() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.shell_text("echo hi", "hello\n");
        fake.on_shell(Some("emu"), "badcmd", ShellReply::fail("device offline"));
        fake.on_shell(
            Some("emu"),
            "bin",
            ShellReply::bytes(vec![0x66, 0x80, 0x6f]),
        );
        let mgr = AdbManager::new().unwrap();

        // Explicit serial, success.
        let r = mgr.shell(Some("emu"), "echo hi");
        assert!(r.success, "{:?}", r.error);
        assert_eq!(r.output.as_deref(), Some("hello\n"));

        // Autodetect serial (None) still works.
        let r = mgr.shell(None, "echo hi");
        assert!(r.success, "{:?}", r.error);

        // Request-level FAIL from the device.
        let r = mgr.shell(Some("emu"), "badcmd");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("shell:"));

        // Unknown serial → transport selection fails.
        let r = mgr.shell(Some("nope"), "echo hi");
        assert!(!r.success);

        // >80-char command exercises the net_brief truncation arm.
        let long_cmd = format!("echo {}", "y".repeat(100));
        let r = mgr.shell(Some("emu"), &long_cmd);
        assert!(r.success, "{:?}", r.error);

        // Invalid UTF-8 stdout goes through the lossy conversion.
        let r = mgr.shell(Some("emu"), "bin");
        assert!(r.success, "{:?}", r.error);
        assert!(r.output.unwrap().contains('\u{FFFD}'));
    }

    #[test]
    fn shell_bytes_ok_and_err() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.shell_text("cat /x", "raw-bytes");
        fake.on_shell(Some("emu"), "badbytes", ShellReply::fail("nope"));
        let mgr = AdbManager::new().unwrap();

        let out = mgr.shell_bytes(Some("emu"), "cat /x").unwrap();
        assert_eq!(out, b"raw-bytes");

        let err = mgr.shell_bytes(Some("emu"), "badbytes").unwrap_err();
        assert!(err.contains("shell:"), "{err}");
    }

    #[test]
    fn push_pull_install_uninstall() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();

        // push — success
        let local = temp_path("push.bin");
        std::fs::write(&local, b"push-data").unwrap();
        let r = mgr.push(
            Some("emu"),
            local.to_str().unwrap(),
            "/data/local/tmp/x.bin",
        );
        assert!(r.success, "{:?}", r.error);
        assert_eq!(
            fake.pushed_file("/data/local/tmp/x.bin").as_deref(),
            Some(&b"push-data"[..])
        );

        // push — local file cannot be opened
        let r = mgr.push(Some("emu"), "/definitely/missing/file.bin", "/data/x");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Failed to open local file"));

        // push — device-side failure (unknown serial → transport error)
        let r = mgr.push(Some("nope"), local.to_str().unwrap(), "/data/x");
        assert!(!r.success);

        // pull — success
        fake.seed_file("/sdcard/in.txt", b"pull-data");
        let out = temp_path("pull.bin");
        let r = mgr.pull(Some("emu"), "/sdcard/in.txt", out.to_str().unwrap());
        assert!(r.success, "{:?}", r.error);
        assert_eq!(std::fs::read(&out).unwrap(), b"pull-data");

        // pull — local file cannot be created (missing parent dir)
        let bad_local = std::env::temp_dir()
            .join("adb_mgr_no_such_dir_xyz")
            .join("out.bin");
        let r = mgr.pull(Some("emu"), "/sdcard/in.txt", bad_local.to_str().unwrap());
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Failed to create local file"));

        // pull — remote file missing on device
        let out2 = temp_path("pull2.bin");
        let r = mgr.pull(Some("emu"), "/sdcard/missing.bin", out2.to_str().unwrap());
        assert!(!r.success);

        // install — success (needs a real .apk file on disk)
        let apk = temp_path("app.apk");
        std::fs::write(&apk, b"fake-apk-bytes").unwrap();
        let r = mgr.install(Some("emu"), apk.to_str().unwrap());
        assert!(r.success, "{:?}", r.error);

        // install — local APK missing
        let r = mgr.install(Some("emu"), "/definitely/missing/app.apk");
        assert!(!r.success);

        // uninstall — success and failure
        let r = mgr.uninstall(Some("emu"), "com.example.app");
        assert!(r.success, "{:?}", r.error);
        let r = mgr.uninstall(Some("nope"), "com.example.app");
        assert!(!r.success);

        let _ = std::fs::remove_file(&local);
        let _ = std::fs::remove_file(&out);
        let _ = std::fs::remove_file(&out2);
        let _ = std::fs::remove_file(&apk);
    }

    #[test]
    fn framebuffer_err_then_ok() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();
        // Nothing programmed → the fake answers a bogus framebuffer version.
        let err = mgr.framebuffer(Some("emu")).unwrap_err();
        assert!(err.starts_with("framebuffer:"), "{err}");

        fake.set_framebuffer(2, 2, vec![255u8; 2 * 2 * 4]);
        let img = mgr.framebuffer(Some("emu")).unwrap();
        assert_eq!(img.width(), 2);
        assert_eq!(img.height(), 2);
    }

    #[test]
    fn forward_and_reverse_ports() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();

        let r = mgr.forward_port(Some("emu"), "localabstract:test", "tcp:1234");
        assert!(r.success, "{:?}", r.error);
        assert!(fake.saw_request("host:forward:localabstract:test;tcp:1234"));

        let r = mgr.forward_port(Some("nope"), "localabstract:x", "tcp:1");
        assert!(!r.success);

        let r = mgr.forward_remove(Some("emu"), "localabstract:test");
        assert!(r.success, "{:?}", r.error);

        let r = mgr.forward_remove(Some("nope"), "localabstract:x");
        assert!(!r.success);

        let r = mgr.reverse_port(Some("emu"), "tcp:8080", "tcp:9090");
        assert!(r.success, "{:?}", r.error);
        assert!(fake.saw_request("reverse:forward:tcp:8080;tcp:9090"));

        let r = mgr.reverse_port(Some("nope"), "tcp:1", "tcp:2");
        assert!(!r.success);

        let r = mgr.reverse_remove(Some("emu"), "tcp:8080");
        assert!(r.success, "{:?}", r.error);

        let r = mgr.reverse_remove(Some("nope"), "tcp:1");
        assert!(!r.success);
    }

    #[test]
    fn remote_connect_disconnect_and_pair() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();

        // Host validation failures (no ADB traffic needed).
        let r = mgr.remote_connect("bad host!", 5555);
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Invalid host"));
        let r = mgr.remote_connect("999.1.1.1", 5555);
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Invalid IPv4"));
        let r = mgr.remote_disconnect("example.com", 5555);
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Invalid IPv4"));
        let r = mgr.pair("bad_host", 5555, "1234");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Invalid host"));
        // Passes the host-charset check but is not a valid IPv4 address.
        let r = mgr.pair("999.1.1.1", 5555, "1234");
        assert!(!r.success);
        assert!(r.error.unwrap().contains("Invalid IPv4"));

        // Happy paths — the fake registers devices like real `adb connect`.
        let r = mgr.remote_connect("10.0.0.9", 5555);
        assert!(r.success, "{:?}", r.error);
        assert!(fake.saw_request("host:connect:10.0.0.9:5555"));
        assert_eq!(fake.device_count(), 2);

        let r = mgr.remote_disconnect("10.0.0.9", 5555);
        assert!(r.success, "{:?}", r.error);
        assert!(fake.saw_request("host:disconnect:10.0.0.9:5555"));

        let r = mgr.pair("10.0.0.10", 5556, "123456");
        assert!(r.success, "{:?}", r.error);
        assert!(fake.saw_request("host:pair:123456:10.0.0.10:5556"));
    }

    #[test]
    fn remote_connect_error_reply() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.set_connect_reply(Some("cannot connect to 10.0.0.1:1".to_string()));
        let mgr = AdbManager::new().unwrap();
        let r = mgr.remote_connect("10.0.0.1", 1);
        assert!(!r.success);
        assert!(r.error.unwrap().contains("connect"));
    }

    #[test]
    fn host_commands_ok_then_kill() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();

        let r = mgr.reconnect_offline();
        assert!(r.success, "{:?}", r.error);
        assert!(fake.saw_request("host:reconnect-offline"));

        // host:kill shuts the whole fake server down — keep it last.
        let r = mgr.kill_server();
        assert!(r.success, "{:?}", r.error);
    }

    #[test]
    fn host_commands_dead_server_errors() {
        let dead = DeadAdb::new();
        let mgr = AdbManager::new().unwrap();
        assert!(!mgr.remote_disconnect("10.0.0.1", 1).success);
        assert!(!mgr.pair("10.0.0.1", 1, "1234").success);
        assert!(!mgr.reconnect_offline().success);
        assert!(!mgr.kill_server().success);
        drop(dead);
    }

    #[test]
    fn start_server_ok_paths() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();

        // `adb_path: None` looks up `adb` on PATH (may be absent — the fake
        // still answers the version probe either way).
        let r = mgr.start_server(None);
        assert!(r.success, "{:?}", r.error);

        // Explicit (bogus) path — spawn fails, version probe still succeeds.
        let r = mgr.start_server(Some(std::path::Path::new("definitely-not-adb")));
        assert!(r.success, "{:?}", r.error);
    }

    #[test]
    fn start_server_err_when_version_fails() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.fail_version();
        let mgr = AdbManager::new().unwrap();
        let r = mgr.start_server(None);
        assert!(!r.success);
        assert!(r.error.unwrap().contains("failed to start"));
    }

    #[test]
    fn shell_result_override_hook() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let mgr = AdbManager::new().unwrap();
        // A success result that also carries an error — unreachable through
        // the real protocol; tools surface `error` as a `warning`.
        adb_shell_result_next(
            "emu",
            AdbResult {
                success: true,
                output: Some("warn-out".to_string()),
                error: Some("warn-err".to_string()),
            },
        );
        let r = mgr.shell(Some("emu"), "anything");
        assert!(r.success);
        assert_eq!(r.output.as_deref(), Some("warn-out"));
        assert_eq!(r.error.as_deref(), Some("warn-err"));
    }

    #[test]
    fn validate_package_name_cases() {
        assert!(validate_package_name("").is_err());
        assert!(validate_package_name("com.example_app").is_ok());
        assert!(validate_package_name("bad-name").is_err());
        assert!(validate_package_name("bad name").is_err());
        assert!(validate_package_name("bad;name").is_err());
    }

    /// Drop a fake `adb` binary into `dir` (executable on unix so `which`
    /// accepts it on the PATH branch).
    fn write_fake_adb(dir: &std::path::Path) -> std::path::PathBuf {
        #[cfg(windows)]
        let name = "adb.exe";
        #[cfg(not(windows))]
        let name = "adb";
        let path = dir.join(name);
        std::fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    #[test]
    fn adb_binary_path_prefers_path_then_none() {
        let mut env = EnvGuard::new();
        let dir = tempfile::tempdir().unwrap();
        // Empty PATH + SDK env pointing at the same empty dir → no adb
        // anywhere (covers the `is_file` miss and the no-SDK arms).
        env.set("PATH", dir.path().to_str().unwrap());
        env.set("ANDROID_HOME", dir.path().to_str().unwrap());
        env.set("ANDROID_SDK_ROOT", dir.path().to_str().unwrap());
        assert_eq!(adb_binary_path(), None);

        // adb on PATH wins over everything else.
        let adb = write_fake_adb(dir.path());
        assert_eq!(adb_binary_path().as_deref(), Some(adb.as_path()));
    }

    #[test]
    fn adb_binary_path_falls_back_to_sdk_platform_tools() {
        let mut env = EnvGuard::new();
        let dir = tempfile::tempdir().unwrap();
        // PATH holds only the (adb-less) tempdir → `which` misses.
        env.set("PATH", dir.path().to_str().unwrap());
        let sdk = dir.path().join("sdk");
        let platform_tools = sdk.join("platform-tools");
        std::fs::create_dir_all(&platform_tools).unwrap();
        env.set("ANDROID_HOME", sdk.to_str().unwrap());
        env.set("ANDROID_SDK_ROOT", sdk.to_str().unwrap());
        // platform-tools exists but has no adb yet → still None.
        assert_eq!(adb_binary_path(), None);

        let adb = write_fake_adb(&platform_tools);
        assert_eq!(adb_binary_path().as_deref(), Some(adb.as_path()));
    }
}
