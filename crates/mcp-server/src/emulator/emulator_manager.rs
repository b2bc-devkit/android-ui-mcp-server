//! Emulator (AVD) manager — wraps Android SDK command-line tools.
//!
//! Replaces `src/emulator/emulatorManager.ts`. Discovers the local Android SDK,
//! lists configured AVDs (via `avdmanager list avd`), cross-references them
//! with running emulator instances (via `adb devices` + `adb emu avd name`),
//! and exposes start/stop/rename/delete operations.

#![allow(
    clippy::manual_let_else,
    clippy::map_unwrap_or,
    reason = "module ported from TS; keep existing control-flow style"
)]

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use tokio::process::Command;
use tokio::sync::broadcast;

/// Windows process creation flag that prevents a console window from appearing.
/// On Windows, `.bat` files (avdmanager.bat, sdkmanager.bat) spawn cmd.exe which
/// would flash a black window on every call. This flag suppresses it.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Wrap a Command with platform-specific flags to hide console windows on Windows.
fn silent_command(program: &std::path::Path) -> Command {
    #[cfg(windows)]
    {
        let mut cmd = Command::new(program);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(windows))]
    {
        Command::new(program)
    }
}

/// A single Android Virtual Device.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorAvd {
    /// AVD name as shown by avdmanager.
    pub name: String,
    /// On-disk path of the .avd directory, when reported.
    pub path: Option<String>,
    /// Target string reported by avdmanager (e.g. "Default Android API").
    pub target: Option<String>,
    /// "Based on" description reported by avdmanager (e.g. the Android release).
    pub based: Option<String>,
    /// Tag/ABI combination reported by avdmanager (e.g. "google_apis/x86_64").
    pub tag_abi: Option<String>,
    /// Whether an emulator instance of this AVD is currently running.
    pub running: bool,
    /// Serial of the running emulator instance (e.g. "emulator-5554"), if running.
    /// Populated by cross-referencing `adb devices` with `adb emu avd name`.
    pub serial: Option<String>,
}

/// A downloadable system image.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemImage {
    /// sdkmanager package path (e.g. "system-images;android-34;google_apis;x86_64").
    pub path: String,
    /// Android API level number (e.g. 34).
    pub api_level: u32,
    /// Display name for the API level — a number for stable releases (e.g. "34")
    /// or a codename for preview/beta versions (e.g. "Baklava").
    pub api_display: String,
    /// Human-readable label for the image (e.g. "Google APIs Intel x86_64").
    pub label: String,
    /// Whether the image is already installed in the SDK.
    pub installed: bool,
}

/// A device profile (from `avdmanager list device`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceProfile {
    /// Profile id accepted by 'avdmanager -d' (e.g. "pixel_6").
    pub id: String,
    /// Display name of the profile (e.g. "Pixel 6").
    pub name: String,
    /// Manufacturer name reported by avdmanager.
    pub manufacturer: String,
}

/// Find the Android SDK root by checking:
/// 1. ANDROID_HOME / ANDROID_SDK_ROOT env vars
/// 2. Standard install locations (Windows: %LOCALAPPDATA%\Android\Sdk, etc.)
/// 3. Path derived from `adb` location if adb is in PATH (sdk root is parent of platform-tools)
fn sdk_root() -> Option<PathBuf> {
    // 1. Env vars
    if let Some(path) =
        std::env::var_os("ANDROID_HOME").or_else(|| std::env::var_os("ANDROID_SDK_ROOT"))
    {
        let path = PathBuf::from(path);
        if path.is_dir() {
            return Some(path);
        }
    }

    // 2. Standard install locations
    let candidates: Vec<PathBuf> = if cfg!(windows) {
        let local_appdata =
            std::env::var_os("LOCALAPPDATA").map_or_else(|| PathBuf::from(""), PathBuf::from);
        vec![
            local_appdata.join("Android").join("Sdk"),
            PathBuf::from(r"C:\Android\Sdk"),
            PathBuf::from(r"C:\Users\Public\Android\Sdk"),
        ]
    } else {
        let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from(""), PathBuf::from);
        vec![
            home.join("Library").join("Android").join("sdk"),
            home.join("Android").join("Sdk"),
            PathBuf::from("/opt/android-sdk"),
        ]
    };

    for candidate in &candidates {
        if candidate.is_dir() {
            return Some(candidate.clone());
        }
    }

    // 3. Derive from adb location — if adb is in PATH, the SDK root is its
    //    grandparent (platform-tools is a direct child of the SDK root).
    if let Ok(adb_path) = which::which("adb")
        && let Some(platform_tools) = adb_path.parent()
        && platform_tools.file_name().and_then(|n| n.to_str()) == Some("platform-tools")
        && let Some(sdk) = platform_tools.parent()
        && sdk.is_dir()
    {
        return Some(sdk.to_path_buf());
    }

    None
}

/// Validate an AVD name — only alphanumeric, underscores, hyphens, and dots.
/// This prevents command injection through `avdmanager` / `emulator` arguments.
fn validate_avd_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("AVD name cannot be empty".to_string());
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return Err(
            "AVD name may only contain letters, digits, underscores, hyphens, and dots".to_string(),
        );
    }
    Ok(())
}

/// Validate a SDK package path (e.g. "system-images;android-34;google_apis;x86_64").
/// Allows alphanumerics, semicolons, underscores, hyphens, and dots.
fn validate_package_path(package: &str) -> Result<(), String> {
    if package.is_empty() {
        return Err("Package path cannot be empty".to_string());
    }
    if !package
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == ';' || c == '_' || c == '-' || c == '.')
    {
        return Err("Package path contains invalid characters".to_string());
    }
    Ok(())
}

/// Find the `avdmanager` binary.
fn avdmanager_path() -> Option<PathBuf> {
    let sdk = sdk_root()?;
    let bin_name = if cfg!(windows) {
        "avdmanager.bat"
    } else {
        "avdmanager"
    };
    let path = sdk
        .join("cmdline-tools")
        .join("latest")
        .join("bin")
        .join(bin_name);
    if path.exists() {
        Some(path)
    } else {
        // Fallback: check if avdmanager is in PATH
        which::which("avdmanager").ok()
    }
}

/// Find the `emulator` binary.
fn emulator_path() -> Option<PathBuf> {
    let sdk = sdk_root()?;
    let bin_name = if cfg!(windows) {
        "emulator.exe"
    } else {
        "emulator"
    };
    let path = sdk.join("emulator").join(bin_name);
    if path.exists() {
        Some(path)
    } else {
        which::which("emulator").ok()
    }
}

/// List all configured AVDs, cross-referenced with running emulator instances.
///
/// # Errors
///
/// Returns `Err` if the SDK root or avdmanager binary cannot be found, or an avdmanager/adb command fails.
pub async fn list_avds() -> Result<Vec<EmulatorAvd>, String> {
    log::trace!("[EMULATOR] list_avds() called");
    let sdk = sdk_root();
    log::trace!("[EMULATOR] sdk_root() = {sdk:?}");

    // `avdmanager` is a Java tool (~1.5–3 s per spawn) while the AVD set
    // only changes on create/delete/rename — diff the AVD directory first
    // and only respawn `avdmanager` when the on-disk state changed.
    let signature = avd_dir_signature();
    let mut avds = if let Some(cached) = cached_avd_list(signature.as_ref()) {
        log::trace!("[EMULATOR] AVD dir unchanged — reusing cached avdmanager output");
        cached
    } else {
        let avdmanager = if let Some(p) = avdmanager_path() {
            log::trace!("[EMULATOR] avdmanager found at: {}", p.display());
            p
        } else {
            log::warn!(
                "[EMULATOR] avdmanager NOT found. Checked ANDROID_HOME/ANDROID_SDK_ROOT env, standard paths, and PATH."
            );
            if let Some(sdk) = &sdk {
                log::warn!(
                    "[EMULATOR] SDK root exists but cmdline-tools/latest/bin/avdmanager.bat not found at: {}",
                    sdk.join("cmdline-tools")
                        .join("latest")
                        .join("bin")
                        .display()
                );
            }
            return Err("avdmanager not found. Set ANDROID_HOME.".to_string());
        };

        let output = silent_command(&avdmanager)
            .args(["list", "avd"])
            .envs(build_command_env())
            .output()
            .await
            .map_err(|e| format!("Failed to run avdmanager: {e}"))?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let parsed = parse_avd_list(&stdout);
        if let Some(sig) = signature {
            *AVD_LIST_CACHE.lock() = Some(AvdListCache {
                signature: sig,
                avds: parsed.clone(),
            });
        }
        parsed
    };

    // Cross-reference with running emulator instances via `adb devices` +
    // `adb emu avd name` to populate the `serial` and `running` fields.
    // Run in a blocking task since ADB shell calls are synchronous.
    // Serials the user manually disconnected are treated as gone everywhere
    // else (sessions list, UIA2 reconcile, the stale-preview reaper) —
    // excluding them here too keeps the AVD card from offering a Preview
    // that the reaper would kill seconds after it starts.
    let excluded: HashSet<String> = match crate::diagnostics::Diagnostics::try_global() {
        Some(d) => d.manual_disconnects().await,
        None => HashSet::new(),
    };
    let running = tokio::task::spawn_blocking(move || running_emulator_serials(&excluded))
        .await
        .map_err(|e| format!("Failed to query running emulators: {e}"))?;
    match &running {
        Ok(running) => {
            log::trace!(
                "[EMULATOR] cross-referencing {} running emulator(s) with {} AVD(s): {:?}",
                running.len(),
                avds.len(),
                running
            );
            for (serial, avd_name) in running {
                for avd in &mut avds {
                    if &avd.name == avd_name {
                        log::trace!(
                            "[EMULATOR] marking AVD {:?} as running, serial={:?}",
                            avd.name,
                            serial
                        );
                        avd.running = true;
                        avd.serial = Some(serial.clone());
                    }
                }
            }
        }
        Err(e) => {
            log::warn!("[EMULATOR] failed to query running emulators: {e}");
        }
    }
    log::trace!(
        "[EMULATOR] list_avds returning {} AVD(s): {:?}",
        avds.len(),
        avds.iter()
            .map(|a| (&a.name, a.running, &a.serial))
            .collect::<Vec<_>>()
    );

    Ok(avds)
}

fn parse_avd_list(output: &str) -> Vec<EmulatorAvd> {
    let mut avds = Vec::new();
    let mut current: Option<EmulatorAvd> = None;

    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Name:") {
            if let Some(avd) = current.take() {
                avds.push(avd);
            }
            current = Some(EmulatorAvd {
                name: trimmed
                    .strip_prefix("Name:")
                    .unwrap_or("")
                    .trim()
                    .to_string(),
                path: None,
                target: None,
                based: None,
                tag_abi: None,
                running: false,
                serial: None,
            });
        } else if let Some(ref mut avd) = current {
            if let Some(val) = trimmed.strip_prefix("Path:") {
                avd.path = Some(val.trim().to_string());
            } else if let Some(val) = trimmed.strip_prefix("Target:") {
                avd.target = Some(val.trim().to_string());
            } else if let Some(val) = trimmed.strip_prefix("Based on:") {
                avd.based = Some(val.trim().to_string());
            } else if let Some(val) = trimmed.strip_prefix("Tag/ABI:") {
                avd.tag_abi = Some(val.trim().to_string());
            }
        }
    }

    if let Some(avd) = current {
        avds.push(avd);
    }

    avds
}

/// Memoized `adb emu avd name` results keyed by serial — see
/// `query_emu_avd_name`. Entries are pruned when a serial disappears from
/// `adb devices` (serials may be recycled by a different AVD on next boot).
static EMU_AVD_NAMES: LazyLock<parking_lot::Mutex<HashMap<String, String>>> =
    LazyLock::new(|| parking_lot::Mutex::new(HashMap::new()));

/// Filesystem signature of one AVD `.ini` file + its `config.ini` target —
/// (ini name, ini mtime ns, ini len, config mtime ns, config len).
type AvdFileSignature = (String, u128, u64, u128, u64);

/// Cached `avdmanager list avd` output, valid while the AVD directory's
/// filesystem signature is unchanged.
struct AvdListCache {
    signature: Vec<AvdFileSignature>,
    avds: Vec<EmulatorAvd>,
}

/// `avdmanager` is a Java tool (~1.5–3 s per spawn) while the AVD set only
/// changes on create/delete/rename — so `list_avds` diffs the AVD
/// directory (a few stat calls) and only respawns `avdmanager` when the
/// on-disk state actually changed.
static AVD_LIST_CACHE: LazyLock<parking_lot::Mutex<Option<AvdListCache>>> =
    LazyLock::new(|| parking_lot::Mutex::new(None));

/// Directory holding AVD `.ini` files — mirrors the Android tools lookup:
/// `$ANDROID_AVD_HOME` → `$ANDROID_SDK_HOME/.android/avd` → `~/.android/avd`.
fn avd_home_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("ANDROID_AVD_HOME") {
        return Some(PathBuf::from(dir));
    }
    if let Some(sdk_home) = std::env::var_os("ANDROID_SDK_HOME") {
        return Some(PathBuf::from(sdk_home).join(".android").join("avd"));
    }
    let home_var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(home_var).map(|h| PathBuf::from(h).join(".android").join("avd"))
}

fn file_mtime_nanos(meta: &std::fs::Metadata) -> u128 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos())
}

/// Filesystem signature of the AVD directory — a few stat/read calls that
/// detect create/delete/rename and `config.ini` edits without respawning
/// the Java-based `avdmanager`. Returns `None` when the dir can't be
/// resolved or listed (the caller then skips the cache entirely).
fn avd_dir_signature() -> Option<Vec<AvdFileSignature>> {
    let dir = avd_home_dir()?;
    let entries = std::fs::read_dir(&dir).ok()?;
    let mut sig = Vec::new();
    for entry in entries.flatten() {
        let ini = entry.path();
        if ini.extension().and_then(|e| e.to_str()) != Some("ini") {
            continue;
        }
        let name = match ini.file_stem() {
            Some(s) => s.to_string_lossy().to_string(),
            None => continue,
        };
        let meta = entry.metadata().ok();
        let ini_mtime = meta.as_ref().map_or(0, file_mtime_nanos);
        let ini_len = meta.as_ref().map_or(0, std::fs::Metadata::len);
        // `X.ini` records the AVD dir via `path=` — it may point outside
        // the AVD home, so resolve the config.ini location per-file.
        let cfg = std::fs::read_to_string(&ini)
            .ok()
            .and_then(|text| {
                text.lines()
                    .find_map(|line| line.strip_prefix("path=").map(str::trim).map(PathBuf::from))
            })
            .and_then(|avd_dir| std::fs::metadata(avd_dir.join("config.ini")).ok());
        sig.push((
            name,
            ini_mtime,
            ini_len,
            cfg.as_ref().map_or(0, file_mtime_nanos),
            cfg.as_ref().map_or(0, std::fs::Metadata::len),
        ));
    }
    sig.sort();
    Some(sig)
}

/// Clone of the cached `avdmanager` output (running/serial cleared) when
/// the AVD directory signature is unchanged; `None` on miss.
fn cached_avd_list(signature: Option<&Vec<AvdFileSignature>>) -> Option<Vec<EmulatorAvd>> {
    let sig = signature?;
    let mut avds = AVD_LIST_CACHE
        .lock()
        .as_ref()
        .filter(|cache| cache.signature == *sig)
        .map(|cache| cache.avds.clone())?;
    for avd in &mut avds {
        avd.running = false;
        avd.serial = None;
    }
    Some(avds)
}

/// Query the AVD name of a running emulator via `adb -s <serial> emu avd name`.
///
/// `adb emu` is an emulator console command (not a shell command), so it must
/// be invoked directly via the adb binary, not through `adb shell`. The
/// `adb_client` crate doesn't support the `emu` subcommand, so we spawn the
/// adb binary directly.
///
/// Returns the AVD name (first non-empty, non-protocol line), or `None` if
/// the command fails or the emulator console isn't ready yet.
///
/// Results are memoized in `EMU_AVD_NAMES` — an emulator's AVD name is
/// fixed for the lifetime of its process, so re-querying on every 30 s
/// refresh just respawns `adb` needlessly.
fn query_emu_avd_name(serial: &str) -> Option<String> {
    if let Some(name) = EMU_AVD_NAMES.lock().get(serial) {
        return Some(name.clone());
    }
    let adb_path = which::which("adb").ok()?;
    let output = mcp_common::process::silent_command(&adb_path)
        .args(["-s", serial, "emu", "avd", "name"])
        .output()
        .ok()?;
    if !output.status.success() {
        log::trace!(
            "[EMULATOR] adb emu avd name for {serial} exited with status {:?}",
            output.status
        );
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    log::trace!("[EMULATOR] adb emu avd name output for {serial}: {text:?}");
    // The emulator console may append an `OK` response line. Use
    // the first non-empty, non-protocol line as the AVD name.
    let name = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.eq_ignore_ascii_case("ok"))?
        .to_string();
    if name.is_empty() {
        None
    } else {
        EMU_AVD_NAMES
            .lock()
            .insert(serial.to_string(), name.clone());
        Some(name)
    }
}

/// Discover running emulator serials and their AVD names.
///
/// Runs `adb devices` to find emulator serials (e.g. "emulator-5554"), then
/// for each runs `adb -s <serial> emu avd name` to get the AVD name.
/// Only serials in `device` state count — an `offline`/`unauthorized` serial
/// is an emulator whose adbd hasn't connected yet, and reporting it as
/// running would fire the frontend's auto-preview while the device is still
/// unusable (and would swallow the real offline→device list change later).
/// Serials in `excluded` (manual disconnects) are skipped too — the rest of
/// the app treats them as gone.
/// Returns a list of (serial, avd_name) pairs.
fn running_emulator_serials(excluded: &HashSet<String>) -> Result<Vec<(String, String)>, String> {
    let manager = AdbManager::new()?;
    let devices = manager.list_devices()?;
    // Drop cached AVD names for serials that went away — a recycled serial
    // may belong to a different AVD after the next boot.
    EMU_AVD_NAMES
        .lock()
        .retain(|serial, _| devices.iter().any(|d| &d.serial == serial));
    log::trace!(
        "[EMULATOR] running_emulator_serials: {} device(s) from adb: {:?}",
        devices.len(),
        devices
            .iter()
            .map(|d| (&d.serial, &d.state))
            .collect::<Vec<_>>()
    );

    let mut result = Vec::new();
    for device in devices {
        // Only consider emulator serials (e.g. "emulator-5554").
        if !device.serial.starts_with("emulator-") {
            log::trace!(
                "[EMULATOR] skipping non-emulator device: {} (state={})",
                device.serial,
                device.state
            );
            continue;
        }
        if excluded.contains(&device.serial) {
            log::trace!(
                "[EMULATOR] skipping {} — manually disconnected",
                device.serial
            );
            continue;
        }
        if device.state != "device" {
            log::trace!(
                "[EMULATOR] skipping {} — not usable yet (state={})",
                device.serial,
                device.state
            );
            continue;
        }
        log::trace!(
            "[EMULATOR] querying AVD name for {} (state={})",
            device.serial,
            device.state
        );
        // Query the AVD name via `adb -s <serial> emu avd name`.
        // This is an emulator console command (NOT a shell command), so we
        // must run `adb emu` directly, not `adb shell emu`.
        // The adb_client crate doesn't support `emu` subcommand, so we
        // invoke the adb binary directly.
        let avd_name = query_emu_avd_name(&device.serial);
        match avd_name {
            Some(name) => {
                log::trace!("[EMULATOR] {} → AVD name: {:?}", device.serial, name);
                result.push((device.serial, name));
            }
            None => {
                log::trace!(
                    "[EMULATOR] {} → emu avd name failed or empty (device may still be booting)",
                    device.serial
                );
            }
        }
    }
    log::trace!(
        "[EMULATOR] running_emulator_serials: found {} running emulator(s): {:?}",
        result.len(),
        result
    );
    Ok(result)
}

/// Start an emulator by AVD name.
///
/// The emulator is launched in **headless mode** (`-no-window`): no GUI
/// window is shown. The device is only visible through the Live Preview
/// (scrcpy video stream). This saves GPU/CPU resources that would otherwise
/// be spent rendering the emulator's own window, and provides a cleaner UX
/// — the user interacts with the device exclusively through this app.
///
/// Additional flags:
/// - `-gpu host` — use the host GPU (Metal on macOS, OpenGL on Linux/Windows)
///   for rendering the guest display surface. This is much faster than
///   software rendering (`swiftshader_indirect`) and dramatically reduces CPU
///   load. Works with `-no-window` because the GPU renders the framebuffer
///   regardless of whether a window is shown.
/// - `-no-audio` — disable audio output (not needed for live preview).
/// - `-no-boot-anim` — skip the boot animation for faster startup.
/// - `-no-snapshot-load` — always cold boot (deterministic state).
/// - `-no-snapshot-save` — don't save snapshot on exit (reduces I/O, faster
///   shutdown).
///
/// # Errors
///
/// Returns `Err` if the AVD name is invalid, the emulator binary cannot be found, or the emulator process fails to spawn.
pub async fn start_avd(name: &str) -> Result<(), String> {
    log::info!("[EMULATOR] start_avd(name={name:?})");
    validate_avd_name(name)?;
    let emulator = if let Some(p) = emulator_path() {
        log::info!("[EMULATOR] emulator binary found at: {}", p.display());
        p
    } else {
        log::warn!("[EMULATOR] emulator binary NOT found");
        return Err("emulator not found. Set ANDROID_HOME.".to_string());
    };

    // Start emulator in detached, headless mode — no GUI window.
    // The device is visible only through the Live Preview (scrcpy).
    silent_command(&emulator)
        .args([
            "-avd",
            name,
            "-no-window",
            "-gpu",
            "host",
            "-no-audio",
            "-no-boot-anim",
            "-no-snapshot-load",
            "-no-snapshot-save",
        ])
        .envs(build_command_env())
        .spawn()
        .map_err(|e| format!("Failed to start emulator: {e}"))?;

    Ok(())
}

/// Max time to wait for a freshly spawned emulator to show up in `adb devices`
/// with state `device` (stage 1 of [`wait_for_emulator_boot`]).
const DEVICE_VISIBLE_TIMEOUT: Duration = Duration::from_secs(60);
/// Max time to wait for `sys.boot_completed=1` once the device is visible
/// (stage 2 of [`wait_for_emulator_boot`]).
const BOOT_COMPLETED_TIMEOUT: Duration = Duration::from_secs(60);
/// Polling interval for `getprop sys.boot_completed` (Android has no push
/// notification for boot completion; the property flip is the standard signal).
const BOOT_COMPLETED_POLL: Duration = Duration::from_secs(1);
/// Safety-net re-check while waiting for a `track-devices` notification, so a
/// missed notification (ADB server restart) can never stall detection.
const DEVICE_VISIBLE_FALLBACK_POLL: Duration = Duration::from_secs(2);
/// The emulator console has no push channel, so the `emu avd name` mapping is
/// retried a bounded number of times after boot completes.
const AVD_NAME_ATTEMPTS: u32 = 2;
const AVD_NAME_RETRY_DELAY: Duration = Duration::from_secs(1);

/// `(serial, state)` for every `emulator-*` entry ADB currently knows about.
fn emulator_device_states() -> Result<Vec<(String, String)>, String> {
    let manager = AdbManager::new()?;
    Ok(manager
        .list_devices()?
        .into_iter()
        .filter(|d| d.serial.starts_with("emulator-"))
        .map(|d| (d.serial, d.state))
        .collect())
}

/// Serials of all emulators ADB currently knows about (any state).
///
/// Capture this *before* [`start_avd`] so [`wait_for_emulator_boot`] can tell
/// the new instance apart from emulators that were already running.
pub async fn known_emulator_serials() -> HashSet<String> {
    tokio::task::spawn_blocking(emulator_device_states)
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default()
        .into_iter()
        .map(|(serial, _)| serial)
        .collect()
}

/// Wait for an emulator started by [`start_avd`] to finish booting, using the
/// standard ADB/Android completion signals instead of blind sleeps:
///
/// 1. **Device visible** — wait for a new `emulator-XXXX` serial (not in
///    `known_serials`) to reach state `device`. Driven by `adb track-devices`
///    notifications on `device_changes`, with a 2 s safety-net re-check.
/// 2. **Boot completed** — poll `getprop sys.boot_completed` until it is `1`.
/// 3. **AVD name mapping** — `adb -s <serial> emu avd name` with a short
///    bounded retry (the emulator console has no push channel).
///
/// Returns the serial of the booted emulator. On timeout returns `Err` — the
/// caller should still refresh the AVD list so the UI never stays stale.
///
/// # Errors
///
/// Returns `Err` if the boot timeout elapses or an ADB query fails.
pub async fn wait_for_emulator_boot<S: BuildHasher + Sync>(
    name: &str,
    known_serials: &HashSet<String, S>,
    device_changes: &mut broadcast::Receiver<()>,
) -> Result<String, String> {
    log::info!(
        "[EMULATOR] wait_for_emulator_boot(name={name:?}) — stage 1: waiting for ADB device"
    );
    let serial = wait_for_new_emulator_device(known_serials, device_changes).await?;

    log::info!("[EMULATOR] {serial}: stage 2 — waiting for sys.boot_completed=1");
    wait_for_boot_completed(&serial).await?;

    log::info!("[EMULATOR] {serial}: stage 3 — resolving AVD name");
    let mut resolved = None;
    for attempt in 1..=AVD_NAME_ATTEMPTS {
        let serial_for_query = serial.clone();
        resolved = tokio::task::spawn_blocking(move || query_emu_avd_name(&serial_for_query))
            .await
            .ok()
            .flatten();
        if resolved.is_some() {
            break;
        }
        log::debug!(
            "[EMULATOR] {serial}: emu avd name not ready (attempt {attempt}/{AVD_NAME_ATTEMPTS})"
        );
        if attempt < AVD_NAME_ATTEMPTS {
            tokio::time::sleep(AVD_NAME_RETRY_DELAY).await;
        }
    }
    match resolved {
        Some(avd) if avd == name => log::info!("[EMULATOR] {serial} booted as AVD {name:?}"),
        Some(avd) => log::warn!(
            "[EMULATOR] {serial} booted but reports AVD {avd:?}, expected {name:?} (another emulator may have started concurrently)"
        ),
        None => log::warn!("[EMULATOR] {serial} booted but `emu avd name` did not answer"),
    }
    Ok(serial)
}

/// Stage 1: block until a new emulator serial reaches state `device`.
async fn wait_for_new_emulator_device<S: BuildHasher + Sync>(
    known_serials: &HashSet<String, S>,
    device_changes: &mut broadcast::Receiver<()>,
) -> Result<String, String> {
    let deadline = tokio::time::Instant::now() + DEVICE_VISIBLE_TIMEOUT;
    let mut last_pending: Vec<(String, String)> = Vec::new();
    loop {
        let states = tokio::task::spawn_blocking(emulator_device_states)
            .await
            .map_err(|e| format!("device query task failed: {e}"))?;
        match states {
            Ok(states) => {
                let mut pending = Vec::new();
                for (serial, state) in states {
                    if known_serials.contains(&serial) {
                        continue;
                    }
                    if state == "device" {
                        return Ok(serial);
                    }
                    pending.push((serial, state));
                }
                // `track-devices` bursts several events per state transition —
                // re-log only when the pending set actually changed.
                if pending != last_pending {
                    if !pending.is_empty() {
                        log::debug!("[EMULATOR] new emulator(s) not ready yet: {pending:?}");
                    }
                    last_pending = pending;
                }
            }
            Err(e) => log::debug!("[EMULATOR] adb devices unavailable while waiting: {e}"),
        }

        let now = tokio::time::Instant::now();
        if now >= deadline {
            return Err(format!(
                "emulator did not appear in `adb devices` within {}s",
                DEVICE_VISIBLE_TIMEOUT.as_secs()
            ));
        }
        let wait = (deadline - now).min(DEVICE_VISIBLE_FALLBACK_POLL);
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            recv = device_changes.recv() => {
                if recv == Err(broadcast::error::RecvError::Closed) {
                    // No more push notifications — fall back to polling only.
                    tokio::time::sleep(wait).await;
                }
            }
        }
    }
}

/// Stage 2: poll `getprop sys.boot_completed` until the system reports `1`.
async fn wait_for_boot_completed(serial: &str) -> Result<(), String> {
    let deadline = tokio::time::Instant::now() + BOOT_COMPLETED_TIMEOUT;
    loop {
        let serial_for_query = serial.to_string();
        let result = tokio::task::spawn_blocking(move || {
            AdbManager::new()
                .map(|m| m.shell(Some(&serial_for_query), "getprop sys.boot_completed"))
        })
        .await
        .map_err(|e| format!("boot query task failed: {e}"))??;
        if result.success && result.output.as_deref().map(str::trim) == Some("1") {
            return Ok(());
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(format!(
                "{serial}: sys.boot_completed not set within {}s",
                BOOT_COMPLETED_TIMEOUT.as_secs()
            ));
        }
        tokio::time::sleep(BOOT_COMPLETED_POLL).await;
    }
}

/// Max time to wait for the `emu kill` console command. On a still-booting
/// emulator the console can stall the response for tens of seconds —
/// the wait is bounded so the stop action (and its UI spinner) can't hang
/// forever. The underlying blocking call may linger on the blocking pool,
/// but the command future resolves promptly.
const EMU_KILL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Stop a running emulator by its serial (e.g. "emulator-5554").
///
/// # Errors
///
/// Returns `Err` if the serial is invalid or the emu kill/adb command fails.
pub async fn stop_avd(serial: &str) -> Result<(), String> {
    log::info!("[EMULATOR] stop_avd(serial={serial:?})");
    let serial_owned = serial.to_string();
    // Spawning adb is synchronous process I/O — run it on the blocking
    // pool, not the async worker, or a stalled spawn starves the runtime.
    let kill = tokio::task::spawn_blocking(move || -> Result<(), String> {
        // `emu kill` is an emulator console command — like `emu avd name`
        // it must be issued as `adb -s <serial> emu kill`. Sending it via
        // `adb shell` fails silently: there is no `emu` binary in the
        // Android shell and the legacy `shell:` service does not report the
        // command's exit code, so the emulator kept running while the stop
        // action reported success.
        let adb_path = which::which("adb").map_err(|e| format!("adb binary not found: {e}"))?;
        let output = mcp_common::process::silent_command(&adb_path)
            .args(["-s", &serial_owned, "emu", "kill"])
            .output()
            .map_err(|e| format!("failed to run `adb emu kill`: {e}"))?;
        if output.status.success() {
            Ok(())
        } else {
            let detail = String::from_utf8_lossy(&output.stderr);
            let detail = detail.trim();
            Err(if detail.is_empty() {
                format!("emu kill failed: adb exited with {}", output.status)
            } else {
                format!("emu kill failed: {detail}")
            })
        }
    });
    match tokio::time::timeout(EMU_KILL_TIMEOUT, kill).await {
        Ok(Ok(result)) => result,
        Ok(Err(e)) => Err(format!("emu kill task failed: {e}")),
        Err(_) => Err(format!(
            "emu kill did not respond within {}s — the emulator may still be booting",
            EMU_KILL_TIMEOUT.as_secs()
        )),
    }
}

/// Rename an AVD.
///
/// # Errors
///
/// Returns `Err` if a name is invalid, the AVD does not exist, or a filesystem rename fails.
pub async fn rename_avd(name: &str, new_name: &str) -> Result<(), String> {
    log::info!("[EMULATOR] rename_avd(name={name:?}, new_name={new_name:?})");
    validate_avd_name(name)?;
    validate_avd_name(new_name)?;
    let avdmanager = avdmanager_path().ok_or_else(|| "avdmanager not found".to_string())?;

    let output = silent_command(&avdmanager)
        .args(["move", "avd", "-n", name, "-r", new_name])
        .envs(build_command_env())
        .output()
        .await
        .map_err(|e| format!("Failed to rename AVD: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

/// Delete an AVD.
///
/// # Errors
///
/// Returns `Err` if the name is invalid, the AVD does not exist, or the .avd directory cannot be removed.
pub async fn delete_avd(name: &str) -> Result<(), String> {
    log::info!("[EMULATOR] delete_avd(name={name:?})");
    validate_avd_name(name)?;
    let avdmanager = avdmanager_path().ok_or_else(|| "avdmanager not found".to_string())?;

    let output = silent_command(&avdmanager)
        .args(["delete", "avd", "-n", name])
        .envs(build_command_env())
        .output()
        .await
        .map_err(|e| format!("Failed to delete AVD: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

/// Create a new AVD.
///
/// # Errors
///
/// Returns `Err` if an argument is invalid, avdmanager cannot be found, or the create command fails.
pub async fn create_avd(name: &str, package: &str, device: &str) -> Result<(), String> {
    log::info!("[EMULATOR] create_avd(name={name:?}, package={package:?}, device={device:?})");
    validate_avd_name(name)?;
    validate_package_path(package)?;
    validate_avd_name(device)?;
    let avdmanager = avdmanager_path().ok_or_else(|| "avdmanager not found".to_string())?;

    let output = silent_command(&avdmanager)
        .args([
            "create", "avd", "-n", name, "-k", package, "-d", device, "--force",
        ])
        .envs(build_command_env())
        .output()
        .await
        .map_err(|e| format!("Failed to create AVD: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

/// List available system images.
///
/// # Errors
///
/// Returns `Err` if the SDK root or sdkmanager binary cannot be found, or the sdkmanager command fails.
pub async fn list_system_images() -> Result<Vec<SystemImage>, String> {
    log::info!("[EMULATOR] list_system_images() called");
    let sdkmanager = {
        let sdk = if let Some(s) = sdk_root() {
            s
        } else {
            log::warn!("[EMULATOR] sdk_root() returned None for list_system_images");
            return Err("ANDROID_HOME not set".to_string());
        };
        let bin_name = if cfg!(windows) {
            "sdkmanager.bat"
        } else {
            "sdkmanager"
        };
        let path = sdk
            .join("cmdline-tools")
            .join("latest")
            .join("bin")
            .join(bin_name);
        if path.exists() {
            log::info!("[EMULATOR] sdkmanager found at: {}", path.display());
        } else {
            log::warn!("[EMULATOR] sdkmanager not found at: {}", path.display());
        }
        path
    };

    let output = silent_command(&sdkmanager)
        .args(["--list"])
        .envs(build_command_env())
        .output()
        .await
        .map_err(|e| format!("Failed to run sdkmanager: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);

    // sdkmanager --list output has sections: "Installed Items:", "Available Items:", "Available Updates:"
    // We track which section we're in to set the `installed` flag.
    let mut in_installed_section = false;
    let mut images = Vec::new();

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Installed Items:") {
            in_installed_section = true;
            continue;
        }
        if trimmed.starts_with("Available Items:")
            || trimmed.starts_with("Available Updates:")
            || trimmed.starts_with("done")
        {
            in_installed_section = false;
            continue;
        }
        if !trimmed.contains("system-images") {
            continue;
        }

        // Path is the first whitespace-delimited token
        let path = trimmed.split_whitespace().next().unwrap_or("").to_string();
        if path.is_empty() {
            continue;
        }

        // Extract API level from path: "system-images;android-34;google_apis;x86_64" → 34
        // Preview/beta versions use codenames instead of numbers (e.g. "android-Baklava").
        // We store the numeric level for sorting (preview = 999 so they appear first)
        // and the display name for the label.
        let android_part = path
            .split(';')
            .find(|part| part.starts_with("android-"))
            .and_then(|part| part.strip_prefix("android-"))
            .unwrap_or("");
        let (api_level, api_display) = android_part.parse::<u32>().map_or_else(
            |_| {
                if android_part.is_empty() {
                    (0, "0".to_string())
                } else {
                    // Preview version with codename (e.g. "Baklava", "VanillaIceCream").
                    // Use a high sort key so previews appear at the top of the list.
                    (999, android_part.to_string())
                }
            },
            |num| (num, num.to_string()),
        );

        // Build a human-readable label from the path components
        // e.g. "system-images;android-34;google_apis;x86_64" → "Android 34 (google_apis x86_64)"
        let parts: Vec<&str> = path.split(';').collect();
        let tag = parts.get(2).copied().unwrap_or("");
        let abi = parts.get(3).copied().unwrap_or("");
        let label = if !tag.is_empty() && !abi.is_empty() {
            format!("Android {api_display} ({tag} {abi})")
        } else if !tag.is_empty() {
            format!("Android {api_display} ({tag})")
        } else {
            format!("Android {api_display}")
        };

        images.push(SystemImage {
            path,
            api_level,
            api_display,
            label,
            installed: in_installed_section,
        });
    }

    // Sort by API level descending (newest/previews first), then by label for
    // stable ordering within the same API level.
    images.sort_by(|a, b| {
        b.api_level
            .cmp(&a.api_level)
            .then_with(|| a.label.cmp(&b.label))
    });

    log::debug!(
        "[emulator_manager::list_system_images] returning {} image(s)",
        images.len()
    );
    Ok(images)
}

/// Install a system image.
///
/// # Errors
///
/// Returns `Err` if the package path is invalid, sdkmanager cannot be found, or the install exits non-zero.
pub async fn install_system_image(package: &str) -> Result<(), String> {
    log::trace!("[emulator_manager::install_system_image] entered with package={package:?}");
    log::info!("[emulator_manager::install_system_image] installing: {package:?}");
    validate_package_path(package)?;
    let sdkmanager = {
        let sdk = sdk_root().ok_or_else(|| {
            log::error!("[emulator_manager::install_system_image] ANDROID_HOME not set");
            "ANDROID_HOME not set".to_string()
        })?;
        let bin_name = if cfg!(windows) {
            "sdkmanager.bat"
        } else {
            "sdkmanager"
        };
        sdk.join("cmdline-tools")
            .join("latest")
            .join("bin")
            .join(bin_name)
    };

    let output = silent_command(&sdkmanager)
        .args([package])
        .envs(build_command_env())
        .output()
        .await
        .map_err(|e| {
            log::error!("[emulator_manager::install_system_image] failed to run sdkmanager: {e}");
            format!("Failed to install system image: {e}")
        })?;

    if output.status.success() {
        log::info!("[emulator_manager::install_system_image] installed: {package:?}");
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&output.stderr).to_string();
        log::error!("[emulator_manager::install_system_image] sdkmanager exited with error: {err}");
        Err(err)
    }
}

/// Install a system image with streaming progress.
///
/// Runs `sdkmanager <package>` and reads stdout/stderr line by line, calling
/// `on_progress` for each line. This lets the HTTP handler forward progress
/// to the frontend via Socket.IO in real time, instead of waiting for the
/// entire (potentially multi-minute) download to finish.
///
/// # Errors
///
/// Returns `Err` if the package path is invalid, sdkmanager cannot be found, or the install exits non-zero.
pub async fn install_system_image_streaming<F>(package: &str, on_progress: F) -> Result<(), String>
where
    F: Fn(&str) + Send + 'static,
{
    use tokio::io::{AsyncBufReadExt, BufReader};

    log::trace!(
        "[emulator_manager::install_system_image_streaming] entered with package={package:?}"
    );
    log::info!("[emulator_manager::install_system_image_streaming] installing: {package:?}");
    validate_package_path(package)?;
    let sdkmanager = {
        let sdk = sdk_root().ok_or_else(|| {
            log::error!("[emulator_manager::install_system_image_streaming] ANDROID_HOME not set");
            "ANDROID_HOME not set".to_string()
        })?;
        let bin_name = if cfg!(windows) {
            "sdkmanager.bat"
        } else {
            "sdkmanager"
        };
        sdk.join("cmdline-tools")
            .join("latest")
            .join("bin")
            .join(bin_name)
    };

    let mut cmd = silent_command(&sdkmanager);
    cmd.args([package]).envs(build_command_env());
    cmd.stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| {
        log::error!(
            "[emulator_manager::install_system_image_streaming] failed to spawn sdkmanager: {e}"
        );
        format!("Failed to spawn sdkmanager: {e}")
    })?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    // Merge stdout and stderr, forwarding each line to on_progress.
    // sdkmanager prints download progress (%, speed, ETA) to stderr and
    // informational messages to stdout.
    let mut stdout_reader = stdout.map(|s| BufReader::new(s).lines());
    let mut stderr_reader = stderr.map(|s| BufReader::new(s).lines());

    loop {
        tokio::select! {
            // Read a line from stdout
            line = async {
                if let Some(ref mut reader) = stdout_reader {
                    reader.next_line().await
                } else {
                    // No stdout — return None to signal EOF
                    Ok::<Option<String>, std::io::Error>(None)
                }
            } => {
                match line {
                    Ok(Some(text)) => on_progress(&text),
                    Ok(None) => { stdout_reader = None; }
                    Err(e) => log::warn!("[emulator_manager::install_system_image_streaming] stdout read error: {e}"),
                }
            }
            // Read a line from stderr
            line = async {
                if let Some(ref mut reader) = stderr_reader {
                    reader.next_line().await
                } else {
                    Ok::<Option<String>, std::io::Error>(None)
                }
            } => {
                match line {
                    Ok(Some(text)) => on_progress(&text),
                    Ok(None) => { stderr_reader = None; }
                    Err(e) => log::warn!("[emulator_manager::install_system_image_streaming] stderr read error: {e}"),
                }
            }
        }

        // Both streams exhausted — stop reading.
        if stdout_reader.is_none() && stderr_reader.is_none() {
            break;
        }
    }

    let status = child.wait().await.map_err(|e| {
        log::error!(
            "[emulator_manager::install_system_image_streaming] failed to wait for sdkmanager: {e}"
        );
        format!("Failed to wait for sdkmanager: {e}")
    })?;

    if status.success() {
        log::info!("[emulator_manager::install_system_image_streaming] installed: {package:?}");
        Ok(())
    } else {
        log::error!(
            "[emulator_manager::install_system_image_streaming] sdkmanager exited with non-zero status: {status:?}"
        );
        Err("sdkmanager exited with non-zero status".to_string())
    }
}

/// List device profiles.
///
/// # Errors
///
/// Returns `Err` if avdmanager cannot be found or the list command fails.
pub async fn list_device_profiles() -> Result<Vec<DeviceProfile>, String> {
    log::trace!("[emulator_manager::list_device_profiles] entered");
    log::info!("[emulator_manager::list_device_profiles] called");
    let avdmanager = avdmanager_path().ok_or_else(|| {
        log::error!("[emulator_manager::list_device_profiles] avdmanager not found");
        "avdmanager not found".to_string()
    })?;

    let output = silent_command(&avdmanager)
        .args(["list", "device"])
        .envs(build_command_env())
        .output()
        .await
        .map_err(|e| {
            log::error!("[emulator_manager::list_device_profiles] failed to run avdmanager: {e}");
            format!("Failed to list devices: {e}")
        })?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let profiles = parse_device_profiles(&stdout);
    log::debug!(
        "[emulator_manager::list_device_profiles] returning {} profile(s)",
        profiles.len()
    );
    Ok(profiles)
}

/// Parse the output of `avdmanager list device` into structured profiles.
///
/// The output looks like:
/// ```text
/// id: 0 or "tv_1080p" Name: TV (1080p) [id]
///     Manufacturer: Generic
/// id: 1 or "tv_720p" Name: TV (720p) [id]
///     Manufacturer: Generic
/// ```
fn parse_device_profiles(output: &str) -> Vec<DeviceProfile> {
    log::trace!(
        "[emulator_manager::parse_device_profiles] entered, output length: {}",
        output.len()
    );
    let mut profiles = Vec::new();
    let mut current_id: Option<String> = None;
    let mut current_name: Option<String> = None;
    let mut current_manufacturer = String::from("Generic");

    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("id:") {
            // Push the previous profile if we were accumulating one.
            if let (Some(id), Some(name)) = (&current_id, &current_name) {
                profiles.push(DeviceProfile {
                    id: id.clone(),
                    name: name.clone(),
                    manufacturer: current_manufacturer.clone(),
                });
            }
            current_manufacturer = String::from("Generic");

            // Parse: id: 0 or "tv_1080p" Name: TV (1080p) [id]
            // Extract the quoted id (e.g. "tv_1080p") or fall back to the
            // numeric id.
            current_id = extract_quoted_or_numeric(trimmed);
            // Extract the Name field from the same line.
            current_name = trimmed
                .split_once("Name:")
                .map(|(_, rest)| rest.trim().trim_end_matches(" [id]").trim().to_string());
        } else if let Some(rest) = trimmed.strip_prefix("Manufacturer:") {
            current_manufacturer = rest.trim().to_string();
        }
    }

    // Push the last profile.
    if let (Some(id), Some(name)) = (&current_id, &current_name) {
        profiles.push(DeviceProfile {
            id: id.clone(),
            name: name.clone(),
            manufacturer: current_manufacturer,
        });
    }

    profiles
}

/// Extract the quoted id from a line like `id: 0 or "tv_1080p" Name: ...`.
/// Falls back to the numeric id if no quoted string is found.
fn extract_quoted_or_numeric(line: &str) -> Option<String> {
    log::trace!("[emulator_manager::extract_quoted_or_numeric] entered with line={line:?}");
    // Try to find a quoted string: "..."
    if let Some(start) = line.find('"')
        && let Some(end) = line[start + 1..].find('"')
    {
        return Some(line[start + 1..start + 1 + end].to_string());
    }
    // Fall back to the numeric id: "id: 0 or ..."
    let after_id = line.strip_prefix("id:")?.trim();
    let num = after_id.split_whitespace().next()?;
    Some(num.to_string())
}

use crate::adb::AdbManager;

/// Check if a `java` at the given JAVA_HOME (or PATH if None) is Java 17+.
///
/// Runs `java -version` and parses the version string. The `java -version`
/// output goes to stderr (not stdout) in all known JDK implementations.
fn check_java_version(java_home: Option<&str>) -> bool {
    log::trace!("[emulator_manager::check_java_version] entered with java_home={java_home:?}");
    let java_exe = if let Some(home) = java_home {
        let exe = if cfg!(windows) { "java.exe" } else { "java" };
        let path = PathBuf::from(home).join("bin").join(exe);
        if !path.exists() {
            log::debug!(
                "[emulator_manager::check_java_version] java binary not found at: {}",
                path.display()
            );
            return false;
        }
        path
    } else {
        // Use `java` from PATH.
        PathBuf::from("java")
    };

    let mut cmd = std::process::Command::new(&java_exe);
    cmd.arg("-version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let output = match cmd.output() {
        Ok(o) => o,
        Err(e) => {
            log::debug!("[emulator_manager::check_java_version] failed to run java -version: {e}");
            return false;
        }
    };
    // `java -version` prints to stderr.
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let result = parse_java_major_version(&combined)
        .map(|major| {
            log::debug!(
                "[emulator_manager::check_java_version] detected Java major version: {major}"
            );
            major >= 17
        })
        .unwrap_or(false);
    if !result {
        log::debug!(
            "[emulator_manager::check_java_version] Java 17+ not found for java_home={java_home:?}"
        );
    }
    result
}

/// Parse the major version from `java -version` output.
///
/// Format: `openjdk version "25.0.3"` or `java version "1.8.0_421"`.
/// Pre-Java-9 used "1.8.0" where the real major is the minor (8).
fn parse_java_major_version(version_output: &str) -> Option<u32> {
    log::trace!("[emulator_manager::parse_java_major_version] entered");
    // Look for `version "X.Y.Z"` or `version "X"`.
    let version_line = version_output.lines().find(|l| l.contains("version"))?;
    let quoted = version_line.split('"').nth(1)?;
    let parts: Vec<&str> = quoted.split('.').collect();
    let major: u32 = parts.first()?.parse().ok()?;
    // Pre-Java-9: "1.8.0" → real major is the second number (8).
    if major == 1 {
        return parts.get(1).and_then(|s| s.parse().ok());
    }
    Some(major)
}

/// Cached `find_java_17_plus` result — detection runs `java -version` per
/// candidate (~100 ms each) and `build_command_env` calls it on every
/// 30 s refresh plus every SDK command. A resolved home is revalidated
/// with a cheap filesystem stat; a negative result expires after
/// `JAVA_HOME_NEGATIVE_TTL` so a JDK installed while the app runs is
/// picked up on the next refresh.
static JAVA_HOME_CACHE: LazyLock<parking_lot::Mutex<Option<JavaHomeCache>>> =
    LazyLock::new(|| parking_lot::Mutex::new(None));

struct JavaHomeCache {
    home: Option<PathBuf>,
    /// When the negative result was stored (unused for positive hits).
    negative_at: Instant,
}

/// How long "no Java 17+ found" stays cached before re-detecting.
const JAVA_HOME_NEGATIVE_TTL: Duration = Duration::from_secs(60);

/// Find a Java 17+ installation suitable for avdmanager/sdkmanager.
///
/// Search order (mirrors `emulatorManager.ts`):
/// 1. `JAVA_HOME` env var (if it points at Java 17+)
/// 2. `java` from PATH (if it's 17+ — resolves actual install path)
/// 3. Android Studio's bundled JBR (per-OS locations)
/// 4. Common JDK install directories (scoop, Eclipse Adoptium, Corretto, etc.)
pub fn find_java_17_plus() -> Option<PathBuf> {
    {
        let cache = JAVA_HOME_CACHE.lock();
        if let Some(cached) = cache.as_ref() {
            match &cached.home {
                Some(home) => {
                    let exe = if cfg!(windows) { "java.exe" } else { "java" };
                    if home.join("bin").join(exe).exists() {
                        return Some(home.clone());
                    }
                    // Resolved home vanished (JDK removed) — re-detect below.
                }
                None => {
                    if cached.negative_at.elapsed() < JAVA_HOME_NEGATIVE_TTL {
                        return None;
                    }
                }
            }
        }
    }
    let home = detect_java_17_plus();
    *JAVA_HOME_CACHE.lock() = Some(JavaHomeCache {
        home: home.clone(),
        negative_at: Instant::now(),
    });
    home
}

/// The actual detection behind `find_java_17_plus` — see its doc comment
/// for the search order.
fn detect_java_17_plus() -> Option<PathBuf> {
    log::trace!("[emulator_manager::detect_java_17_plus] entered");
    // 1. Check JAVA_HOME.
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        let home_str = home.to_string_lossy();
        log::debug!("[emulator_manager::detect_java_17_plus] checking JAVA_HOME: {home_str}");
        if check_java_version(Some(&home_str)) {
            log::debug!("[emulator_manager::detect_java_17_plus] using JAVA_HOME: {home_str}");
            return Some(PathBuf::from(home));
        }
    }

    // 2. Check java from PATH.
    if let Some(home) = resolve_java_home_from_path() {
        log::debug!(
            "[emulator_manager::detect_java_17_plus] using java from PATH: {}",
            home.display()
        );
        return Some(home);
    }

    // 3. Android Studio bundled JBR.
    let jbr_candidates: Vec<PathBuf> = if cfg!(windows) {
        let program_files = std::env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Program Files"));
        let program_files_x86 = std::env::var_os("ProgramFiles(x86)")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Program Files (x86)"));
        let localappdata = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_default();
        vec![
            program_files
                .join("Android")
                .join("Android Studio")
                .join("jbr"),
            program_files_x86
                .join("Android")
                .join("Android Studio")
                .join("jbr"),
            localappdata
                .join("Programs")
                .join("Android Studio")
                .join("jbr"),
        ]
    } else if cfg!(target_os = "macos") {
        vec![PathBuf::from(
            "/Applications/Android Studio.app/Contents/jbr/Contents/Home",
        )]
    } else {
        // Linux
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        vec![
            home.join(".local")
                .join("share")
                .join("android-studio")
                .join("jbr"),
        ]
    };
    for jbr in &jbr_candidates {
        if jbr.exists() && check_java_version(Some(&jbr.to_string_lossy())) {
            log::debug!(
                "[emulator_manager::detect_java_17_plus] using Android Studio JBR: {}",
                jbr.display()
            );
            return Some(jbr.clone());
        }
    }

    // 4. Common JDK install directories.
    let jdk_roots: Vec<PathBuf> = if cfg!(windows) {
        let program_files = std::env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Program Files"));
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_default();
        let localappdata = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_default();
        vec![
            program_files.join("Java"),
            program_files.join("Eclipse Adoptium"),
            program_files.join("Amazon Corretto"),
            home.join("scoop").join("apps"),
            localappdata.join("Programs").join("Eclipse Adoptium"),
        ]
    } else if cfg!(target_os = "macos") {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        vec![
            PathBuf::from("/Library/Java/JavaVirtualMachines"),
            home.join("Library")
                .join("Java")
                .join("JavaVirtualMachines"),
        ]
    } else {
        // Linux
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        vec![
            PathBuf::from("/usr/lib/jvm"),
            home.join(".sdkman").join("candidates").join("java"),
        ]
    };

    for root in &jdk_roots {
        if !root.exists() {
            continue;
        }
        if let Ok(entries) = std::fs::read_dir(root) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                // scoop uses "<name>/current" layout; others use direct JDK dirs.
                let jdk_home = if name == "current" || name.contains("jdk") {
                    entry.path().join("current")
                } else {
                    entry.path()
                };
                // macOS .jdk dirs: actual home is Contents/Home.
                let mac_home = jdk_home.join("Contents").join("Home");
                for candidate in [mac_home, jdk_home] {
                    if candidate.exists() && check_java_version(Some(&candidate.to_string_lossy()))
                    {
                        log::debug!(
                            "[emulator_manager::detect_java_17_plus] using JDK: {}",
                            candidate.display()
                        );
                        return Some(candidate);
                    }
                }
            }
        }
    }

    log::debug!("[emulator_manager::detect_java_17_plus] no Java 17+ found");
    None
}

/// Resolve the JAVA_HOME for the `java` found in PATH, if it's Java 17+.
fn resolve_java_home_from_path() -> Option<PathBuf> {
    log::trace!("[emulator_manager::resolve_java_home_from_path] entered");
    if !check_java_version(None) {
        log::debug!("[emulator_manager::resolve_java_home_from_path] java from PATH is not 17+");
        return None;
    }
    // Use `which java` to find the binary path, then walk up to the JDK root.
    let java_path = which::which("java").ok()?;
    // java is at <java_home>/bin/java[.exe] → JAVA_HOME = dirname(dirname(java_path))
    let bin_dir = java_path.parent()?;
    let home_dir = bin_dir.parent()?;
    // Verify it has bin/java.
    let exe = if cfg!(windows) { "java.exe" } else { "java" };
    let expected = home_dir.join("bin").join(exe);
    if expected.exists() {
        log::debug!(
            "[emulator_manager::resolve_java_home_from_path] resolved JAVA_HOME from PATH: {}",
            home_dir.display()
        );
        Some(home_dir.to_path_buf())
    } else {
        log::debug!(
            "[emulator_manager::resolve_java_home_from_path] expected java binary not found at: {}",
            expected.display()
        );
        None
    }
}

/// Build the environment for running avdmanager/sdkmanager/emulator commands.
/// Sets `JAVA_HOME` to a Java 17+ installation if one is found.
fn build_command_env() -> std::collections::HashMap<String, String> {
    log::trace!("[emulator_manager::build_command_env] entered");
    let mut env: std::collections::HashMap<String, String> = std::env::vars().collect();
    if let Some(java_home) = find_java_17_plus() {
        log::debug!(
            "[emulator_manager::build_command_env] setting JAVA_HOME={}",
            java_home.display()
        );
        env.insert(
            "JAVA_HOME".to_string(),
            java_home.to_string_lossy().to_string(),
        );
    } else {
        log::warn!("[emulator_manager::build_command_env] no Java 17+ found — JAVA_HOME not set");
    }
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_avd_name_accepts_valid_names() {
        assert!(validate_avd_name("Pixel_7").is_ok());
        assert!(validate_avd_name("pixel-7").is_ok());
        assert!(validate_avd_name("Pixel.7").is_ok());
        assert!(validate_avd_name("Pixel7").is_ok());
        assert!(validate_avd_name("A").is_ok());
    }

    #[test]
    fn validate_avd_name_rejects_empty() {
        assert!(validate_avd_name("").is_err());
    }

    #[test]
    fn validate_avd_name_rejects_invalid_chars() {
        assert!(validate_avd_name("Pixel 7").is_err()); // space
        assert!(validate_avd_name("Pixel/7").is_err()); // slash
        assert!(validate_avd_name("Pixel:7").is_err()); // colon
        assert!(validate_avd_name("Pixel@7").is_err()); // at
        assert!(validate_avd_name("Pixel+7").is_err()); // plus
        assert!(validate_avd_name("Pixel(7)").is_err()); // parens
    }

    #[test]
    fn validate_avd_name_rejects_non_ascii() {
        assert!(validate_avd_name("Pixél").is_err());
        assert!(validate_avd_name("Pixel7™").is_err());
    }

    #[test]
    fn validate_package_path_accepts_valid() {
        assert!(validate_package_path("system-images;android-34;google_apis;x86_64").is_ok());
        assert!(validate_package_path("platform-tools").is_ok());
        assert!(validate_package_path("platforms;android-34").is_ok());
    }

    #[test]
    fn validate_package_path_rejects_empty() {
        assert!(validate_package_path("").is_err());
    }

    #[test]
    fn validate_package_path_rejects_invalid_chars() {
        assert!(validate_package_path("system images").is_err()); // space
        assert!(validate_package_path("system-images|android-34").is_err()); // pipe
        assert!(validate_package_path("system-images&android-34").is_err()); // ampersand
    }

    #[test]
    fn parse_avd_list_single_entry() {
        let output = "Name: Pixel_7\nPath: /home/user/.android/avd/Pixel_7.avd\nTarget: Google APIs (Google Inc.)\nBased on: Android API 34\nTag/ABI: google_apis/x86_64\n";
        let avds = parse_avd_list(output);
        assert_eq!(avds.len(), 1);
        assert_eq!(avds[0].name, "Pixel_7");
        assert_eq!(
            avds[0].path.as_deref(),
            Some("/home/user/.android/avd/Pixel_7.avd")
        );
        assert_eq!(avds[0].target.as_deref(), Some("Google APIs (Google Inc.)"));
        assert_eq!(avds[0].based.as_deref(), Some("Android API 34"));
        assert_eq!(avds[0].tag_abi.as_deref(), Some("google_apis/x86_64"));
        assert!(!avds[0].running);
    }

    #[test]
    fn parse_avd_list_multiple_entries() {
        let output = "\
Name: Pixel_7
Path: /avd/Pixel_7.avd
Target: Google APIs
Name: Pixel_8
Path: /avd/Pixel_8.avd
Target: Google APIs
";
        let avds = parse_avd_list(output);
        assert_eq!(avds.len(), 2);
        assert_eq!(avds[0].name, "Pixel_7");
        assert_eq!(avds[1].name, "Pixel_8");
    }

    #[test]
    fn parse_avd_list_empty_output() {
        assert_eq!(parse_avd_list(""), Vec::<EmulatorAvd>::new());
        assert_eq!(
            parse_avd_list("no avds here\njust text"),
            Vec::<EmulatorAvd>::new()
        );
    }

    #[test]
    fn parse_avd_list_partial_entry_missing_fields() {
        let output = "Name: OnlyName\n";
        let avds = parse_avd_list(output);
        assert_eq!(avds.len(), 1);
        assert_eq!(avds[0].name, "OnlyName");
        assert_eq!(avds[0].path, None);
        assert_eq!(avds[0].target, None);
    }

    #[test]
    fn parse_device_profiles_quoted_id() {
        let output = "\
id: 0 or \"tv_1080p\" Name: TV (1080p) [id]
Manufacturer: Generic
id: 1 or \"galaxy_nexus\" Name: Galaxy Nexus [id]
Manufacturer: Samsung
";
        let profiles = parse_device_profiles(output);
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].id, "tv_1080p");
        assert_eq!(profiles[0].name, "TV (1080p)");
        assert_eq!(profiles[0].manufacturer, "Generic");
        assert_eq!(profiles[1].id, "galaxy_nexus");
        assert_eq!(profiles[1].name, "Galaxy Nexus");
        assert_eq!(profiles[1].manufacturer, "Samsung");
    }

    #[test]
    fn parse_device_profiles_numeric_id_fallback() {
        let output = "id: 5 Name: Some Device [id]\nManufacturer: Generic\n";
        let profiles = parse_device_profiles(output);
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].id, "5");
        assert_eq!(profiles[0].name, "Some Device");
    }

    #[test]
    fn parse_device_profiles_empty() {
        assert!(parse_device_profiles("").is_empty());
        assert!(parse_device_profiles("no profiles here").is_empty());
    }

    #[test]
    fn extract_quoted_or_numeric_prefers_quoted() {
        assert_eq!(
            extract_quoted_or_numeric("id: 0 or \"tv_1080p\" Name: ..."),
            Some("tv_1080p".to_string())
        );
    }

    #[test]
    fn extract_quoted_or_numeric_falls_back_to_numeric() {
        assert_eq!(
            extract_quoted_or_numeric("id: 5 Name: ..."),
            Some("5".to_string())
        );
    }

    #[test]
    fn extract_quoted_or_numeric_returns_none_without_id_prefix() {
        assert_eq!(extract_quoted_or_numeric("no id prefix"), None);
    }

    #[test]
    fn extract_quoted_or_numeric_handles_unclosed_quote() {
        // Unclosed quote — falls back to numeric id.
        assert_eq!(
            extract_quoted_or_numeric("id: 5 or \"unclosed Name: ..."),
            Some("5".to_string())
        );
    }
}
