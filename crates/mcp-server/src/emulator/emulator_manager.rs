//! Emulator (AVD) manager — wraps Android SDK command-line tools.
//!
//! Replaces `src/emulator/emulatorManager.ts`. Discovers the local Android SDK,
//! lists configured AVDs (scans the AVD home directly — no Java spawn),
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

    // Scan the AVD home directory directly — each `<name>.ini` points at its
    // `.avd` dir, `config.ini` carries tag/ABI/target, and the linked system
    // image's `source.properties` carries the API level and vendor. That is
    // the same data `avdmanager list avd` reports, without spawning the
    // multi-second Java tool on every refresh.
    let mut avds = list_avds_from_disk(sdk.as_deref());
    log::trace!("[EMULATOR] disk scan found {} AVD(s)", avds.len());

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
        Ok(RunningEmulators {
            resolved: running,
            unresolved,
            wedged,
        }) => {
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
            // Last resort: a QEMU serial whose console never answers
            // `emu avd name` (dead console, still finishing boot) — when
            // exactly one serial is unresolved AND exactly one AVD is
            // unclaimed, attribute them. `emulator-N` serials only come
            // from QEMU, and a foreign emulator would have answered the
            // console query — so the remaining pair is almost certainly
            // the same instance.
            if unresolved.len() == 1 {
                let mut unclaimed = avds.iter_mut().filter(|a| !a.running);
                if let (Some(avd), None) = (unclaimed.next(), unclaimed.next()) {
                    log::info!(
                        "[EMULATOR] heuristic match: {} ↔ {:?} (console query failed; sole unclaimed pair)",
                        unresolved[0],
                        avd.name
                    );
                    avd.running = true;
                    avd.serial = Some(unresolved[0].clone());
                }
            }
            if !wedged.is_empty() {
                heal_wedged_emulators(wedged, &avds).await;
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

/// List AVDs by scanning the AVD home directly — the same on-disk data
/// `avdmanager` reports, without the multi-second JVM spawn. A missing or
/// unreadable directory simply means "no AVDs configured".
fn list_avds_from_disk(sdk: Option<&std::path::Path>) -> Vec<EmulatorAvd> {
    let Some(home) = avd_home_dir() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&home) else {
        return Vec::new();
    };
    let mut avds: Vec<EmulatorAvd> = entries
        .flatten()
        .filter_map(|entry| avd_from_ini(&entry.path(), sdk))
        .collect();
    avds.sort_by(|a, b| a.name.cmp(&b.name));
    avds
}

/// Build an `EmulatorAvd` from one `<name>.ini` descriptor: `path=` points
/// at the `.avd` dir, its `config.ini` carries tag/ABI/target, and the
/// system image referenced by `image.sysdir.1` has a `source.properties`
/// with the authoritative API level and vendor. Returns `None` for
/// non-`.ini` files or files without a usable name.
fn avd_from_ini(ini_path: &std::path::Path, sdk: Option<&std::path::Path>) -> Option<EmulatorAvd> {
    if ini_path.extension().and_then(|e| e.to_str()) != Some("ini") {
        return None;
    }
    let name = ini_path.file_stem()?.to_string_lossy().to_string();
    if name.is_empty() {
        return None;
    }
    let ini = read_key_value_file(ini_path);
    let avd_dir = ini
        .get("path")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            ini_path
                .parent()
                .map(|dir| dir.join(format!("{name}.avd")))
                .unwrap_or_default()
        });
    let path = ini.get("path").cloned().or_else(|| {
        avd_dir
            .is_dir()
            .then(|| avd_dir.to_string_lossy().to_string())
    });
    let config = read_key_value_file(&avd_dir.join("config.ini"));

    // `image.sysdir.1` is relative to the SDK root (e.g.
    // "system-images\android-36.1\google_apis_playstore\x86_64\"); its
    // source.properties is the authoritative image metadata.
    let image_props = config
        .get("image.sysdir.1")
        .map(|sysdir| sysdir.trim_end_matches(['/', '\\']))
        .and_then(|sysdir| sdk.map(|s| s.join(sysdir)))
        .map(|dir| read_key_value_file(&dir.join("source.properties")))
        .unwrap_or_default();
    let prop = |config_key: &str, prop_key: &str| -> Option<String> {
        image_props
            .get(prop_key)
            .or_else(|| config.get(config_key))
            .filter(|v| !v.is_empty())
            .cloned()
    };

    let tag_id = prop("tag.id", "SystemImage.TagId");
    let abi = prop("abi.type", "SystemImage.Abi");
    let tag_abi = match (tag_id, abi) {
        (Some(tag), Some(abi)) => Some(format!("{tag}/{abi}")),
        _ => None,
    };
    let api_level = image_props
        .get("AndroidVersion.ApiLevel")
        .cloned()
        .or_else(|| {
            config
                .get("target")
                .and_then(|t| t.strip_prefix("android-").map(str::to_string))
        });
    let based = api_level.as_deref().map(android_release_label);
    let tag_display = prop("tag.display", "SystemImage.TagDisplay");
    let vendor = image_props.get("Addon.VendorDisplay");
    let target = match (tag_display, vendor) {
        (Some(td), Some(v)) => Some(format!("{td} ({v})")),
        (Some(td), None) => Some(td),
        _ => config.get("target").cloned(),
    };

    Some(EmulatorAvd {
        name,
        path,
        target,
        based,
        tag_abi,
        running: false,
        serial: None,
    })
}

/// Parse a Java-properties-style `key=value` file (`config.ini`,
/// `source.properties`, the AVD `.ini` descriptor) into a map. `#` comments
/// and non-`key=value` lines are skipped.
fn read_key_value_file(path: &std::path::Path) -> HashMap<String, String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    parse_key_value(&text)
}

fn parse_key_value(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            line.split_once('=')
        })
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

/// Human label for an API level, e.g. `"Android 16.0 (Baklava)"` — the same
/// "Based on" wording `avdmanager` prints. Extension levels bump the minor
/// version (`"36.1"` → `"Android 16.1 (Baklava)"`); unknown majors fall back
/// to `"Android API <level>"`.
fn android_release_label(api_level: &str) -> String {
    let trimmed = api_level.trim().trim_start_matches("android-");
    let mut parts = trimmed.split('.');
    let Some(major) = parts.next().and_then(|s| s.parse::<u32>().ok()) else {
        return format!("Android API {api_level}");
    };
    let minor = parts.next().and_then(|s| s.parse::<u32>().ok());
    let (version, dessert) = match major {
        21 => ("5.0", "Lollipop"),
        22 => ("5.1", "Lollipop"),
        23 => ("6.0", "Marshmallow"),
        24 => ("7.0", "Nougat"),
        25 => ("7.1", "Nougat"),
        26 => ("8.0", "Oreo"),
        27 => ("8.1", "Oreo"),
        28 => ("9.0", "Pie"),
        29 => ("10.0", "QuinceTart"),
        30 => ("11.0", "RedVelvetCake"),
        31 => ("12.0", "SnowCone"),
        32 => ("12.1", "SnowCone"),
        33 => ("13.0", "Tiramisu"),
        34 => ("14.0", "UpsideDownCake"),
        35 => ("15.0", "VanillaIceCream"),
        36 => ("16.0", "Baklava"),
        _ => return format!("Android API {trimmed}"),
    };
    let version = minor.map_or_else(
        || version.to_string(),
        |m| format!("{}.{}", version.trim_end_matches(".0"), m),
    );
    format!("Android {version} ({dessert})")
}

/// Memoized `adb emu avd name` results keyed by serial — see
/// `query_emu_avd_name`. Entries are pruned when a serial disappears from
/// `adb devices` (serials may be recycled by a different AVD on next boot).
static EMU_AVD_NAMES: LazyLock<parking_lot::Mutex<HashMap<String, String>>> =
    LazyLock::new(|| parking_lot::Mutex::new(HashMap::new()));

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
/// Deadline for `adb -s <serial> emu avd name` — it normally answers in
/// ~200 ms, but the emulator console can stop responding on a wedged or
/// half-dead emulator, and `Command::output()` has no built-in timeout:
/// without a deadline the caller's thread blocks forever (which previously
/// kept `refresh_lock` and the AVD list stuck on skeletons).
const EMU_AVD_NAME_TIMEOUT: Duration = Duration::from_secs(3);

/// How long `emu avd name` keeps being retried for a serial whose console
/// fails — the boot window in which the console may start answering.
const EMU_NAME_PROBE_GRACE: Duration = Duration::from_secs(60);
/// Once the grace window passes, the serial is parked for this long (no
/// console query on every refresh — each failure costs ~2 s of console
/// latency), then re-probed once in case the console recovered.
const EMU_NAME_PARK_TTL: Duration = Duration::from_secs(300);

/// serial → (first failure time, parked-logged) for serials whose emulator
/// console does not answer `emu avd name`. Drives the failure budget in
/// [`query_emu_avd_name`].
static EMU_AVD_NAME_FAILURES: LazyLock<
    parking_lot::Mutex<HashMap<String, (std::time::Instant, bool)>>,
> = LazyLock::new(|| parking_lot::Mutex::new(HashMap::new()));

fn query_emu_avd_name(serial: &str) -> Option<String> {
    if let Some(name) = EMU_AVD_NAMES.lock().get(serial) {
        return Some(name.clone());
    }
    // Failure budget: a serial whose console keeps failing is parked after
    // EMU_NAME_PROBE_GRACE so a dead console cannot add ~2 s to every
    // refresh forever.
    {
        let mut failures = EMU_AVD_NAME_FAILURES.lock();
        if let Some((first, parked_logged)) = failures.get_mut(serial) {
            let elapsed = first.elapsed();
            if elapsed >= EMU_NAME_PROBE_GRACE {
                if elapsed < EMU_NAME_PARK_TTL {
                    if !*parked_logged {
                        *parked_logged = true;
                        log::info!(
                            "[EMULATOR] {serial}: emu avd name keeps failing — parking console queries for {}s",
                            EMU_NAME_PARK_TTL.as_secs()
                        );
                    }
                    return None;
                }
                // Park TTL elapsed — give the console one fresh probe.
                failures.remove(serial);
            }
        }
    }
    let adb_path = which::which("adb").ok()?;
    let Some(output) = mcp_common::process::command_output_with_timeout(
        &adb_path,
        &["-s", serial, "emu", "avd", "name"],
        EMU_AVD_NAME_TIMEOUT,
    ) else {
        log::warn!(
            "[EMULATOR] adb emu avd name for {serial} timed out after {EMU_AVD_NAME_TIMEOUT:?}"
        );
        EMU_AVD_NAME_FAILURES
            .lock()
            .entry(serial.to_string())
            .or_insert_with(|| (std::time::Instant::now(), false));
        return None;
    };
    if !output.status.success() {
        log::trace!(
            "[EMULATOR] adb emu avd name for {serial} exited with status {:?}",
            output.status
        );
        EMU_AVD_NAME_FAILURES
            .lock()
            .entry(serial.to_string())
            .or_insert_with(|| (std::time::Instant::now(), false));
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
        EMU_AVD_NAME_FAILURES
            .lock()
            .entry(serial.to_string())
            .or_insert_with(|| (std::time::Instant::now(), false));
        None
    } else {
        EMU_AVD_NAME_FAILURES.lock().remove(serial);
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
/// Result of [`running_emulator_serials`].
struct RunningEmulators {
    /// `(serial, avd_name)` pairs whose console answered `emu avd name`.
    resolved: Vec<(String, String)>,
    /// Serials that did not answer — still booting, or parked after
    /// repeated console failures.
    unresolved: Vec<String>,
    /// Serials confirmed wedged (console dead for a sustained period AND
    /// adbd shell hangs); their QEMU process has already been killed.
    wedged: Vec<String>,
}

fn running_emulator_serials(excluded: &HashSet<String>) -> Result<RunningEmulators, String> {
    let manager = AdbManager::new()?;
    let devices = manager.list_devices()?;
    // Drop cached AVD names for serials that went away — a recycled serial
    // may belong to a different AVD after the next boot.
    EMU_AVD_NAMES
        .lock()
        .retain(|serial, _| devices.iter().any(|d| &d.serial == serial));
    EMU_AVD_NAME_FAILURES
        .lock()
        .retain(|serial, _| devices.iter().any(|d| &d.serial == serial));
    MANUALLY_STOPPED
        .lock()
        .retain(|_, stopped| stopped.elapsed() < MANUAL_STOP_GRACE);
    log::trace!(
        "[EMULATOR] running_emulator_serials: {} device(s) from adb: {:?}",
        devices.len(),
        devices
            .iter()
            .map(|d| (&d.serial, &d.state))
            .collect::<Vec<_>>()
    );

    let mut candidates = Vec::new();
    for device in &devices {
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
        candidates.push(device.serial.clone());
    }
    // Each `adb -s <serial> emu avd name` round-trip costs ~200 ms of
    // emulator-console latency — query the serials concurrently instead of
    // serially so N running emulators don't multiply the refresh time.
    // (It is an emulator console command, NOT a shell command, and the
    // adb_client crate lacks the `emu` subcommand, so the adb binary is
    // spawned directly inside `query_emu_avd_name`.)
    let resolved: Vec<(String, Option<String>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = candidates
            .iter()
            .map(|serial| scope.spawn(move || query_emu_avd_name(serial)))
            .collect();
        candidates
            .iter()
            .cloned()
            .zip(handles)
            .map(|(serial, handle)| (serial, handle.join().ok().flatten()))
            .collect()
    });
    let mut result = Vec::new();
    let mut unresolved = Vec::new();
    for (serial, avd_name) in resolved {
        if let Some(name) = avd_name {
            log::trace!("[EMULATOR] {serial} → AVD name: {name:?}");
            result.push((serial, name));
        } else {
            log::trace!(
                "[EMULATOR] {serial} → emu avd name failed or empty (console dead or still booting)"
            );
            unresolved.push(serial);
        }
    }
    // Self-heal: an unresolved serial whose console has been failing past
    // the grace window gets one bounded shell probe — if adbd also hangs,
    // the emulator is a zombie (QEMU keeps the adb transport alive so adb
    // still lists it as `device`, but nothing inside answers). Kill its
    // process so adb drops the serial; the caller restarts the AVD.
    let mut wedged = Vec::new();
    unresolved.retain(|serial| {
        if !(console_is_parked(serial) && adbd_probe_hangs(serial)) {
            return true;
        }
        log::warn!(
            "[EMULATOR] {serial}: wedged emulator detected (console dead ≥ {}s + adbd shell hangs) — killing process",
            EMU_NAME_PROBE_GRACE.as_secs()
        );
        match kill_emulator_process(serial) {
            Ok(()) => {
                log::info!("[EMULATOR] {serial}: wedged emulator process killed");
                wedged.push(serial.clone());
                false
            }
            // Kill failed — keep the serial unresolved so it still shows as
            // running (it genuinely still is); restarting its AVD now would
            // spawn a second instance next to the zombie.
            Err(e) => {
                log::error!("[EMULATOR] {serial}: failed to kill wedged emulator: {e}");
                true
            }
        }
    });
    log::trace!(
        "[EMULATOR] running_emulator_serials: found {} running emulator(s): {:?} ({} unresolved serial(s))",
        result.len(),
        result,
        unresolved.len()
    );
    Ok(RunningEmulators {
        resolved: result,
        unresolved,
        wedged,
    })
}

/// `true` while `emu avd name` for the serial is parked — the console has
/// been failing longer than [`EMU_NAME_PROBE_GRACE`].
fn console_is_parked(serial: &str) -> bool {
    EMU_AVD_NAME_FAILURES
        .lock()
        .get(serial)
        .is_some_and(|(first, _)| first.elapsed() >= EMU_NAME_PROBE_GRACE)
}

/// `true` when `adb shell getprop` hangs — adbd accepted the transport but
/// never answers (wedged emulator). A live or still-booting device answers
/// or fails fast, well under the deadline.
const WEDGED_PROBE_TIMEOUT: Duration = Duration::from_secs(5);

fn adbd_probe_hangs(serial: &str) -> bool {
    let Ok(adb) = which::which("adb") else {
        return false;
    };
    let hung = mcp_common::process::command_output_with_timeout(
        &adb,
        &["-s", serial, "shell", "getprop", "sys.boot_completed"],
        WEDGED_PROBE_TIMEOUT,
    )
    .is_none();
    if hung {
        log::warn!(
            "[EMULATOR] {serial}: adbd shell probe timed out after {WEDGED_PROBE_TIMEOUT:?}"
        );
    }
    hung
}

/// Serials the user stopped via `stop_avd` within this window — the
/// self-healer must not resurrect an emulator the user just asked to stop
/// (a concurrent refresh may detect it as wedged mid-shutdown).
const MANUAL_STOP_GRACE: Duration = Duration::from_secs(120);

/// Minimum interval between auto-restarts of the same AVD after a wedged
/// kill — bounds a kill→restart→wedge loop on a broken image.
const WEDGED_RESTART_COOLDOWN: Duration = Duration::from_secs(15 * 60);

static MANUALLY_STOPPED: LazyLock<parking_lot::Mutex<HashMap<String, std::time::Instant>>> =
    LazyLock::new(|| parking_lot::Mutex::new(HashMap::new()));
static WEDGED_RESTARTS: LazyLock<parking_lot::Mutex<HashMap<String, std::time::Instant>>> =
    LazyLock::new(|| parking_lot::Mutex::new(HashMap::new()));

/// Restart the AVD that owned each killed wedged serial. The owning AVD is
/// identified by the same sole-unclaimed-pair rule as the heuristic match
/// in `list_avds` — if it cannot be attributed unambiguously, the emulator
/// is left stopped rather than restarting the wrong AVD.
async fn heal_wedged_emulators(wedged: &[String], avds: &[EmulatorAvd]) {
    let [serial] = wedged else {
        if !wedged.is_empty() {
            log::warn!(
                "[EMULATOR] self-heal: {} wedged emulators killed — AVD attribution ambiguous, leaving stopped",
                wedged.len()
            );
        }
        return;
    };
    if MANUALLY_STOPPED
        .lock()
        .get(serial)
        .is_some_and(|stopped| stopped.elapsed() < MANUAL_STOP_GRACE)
    {
        log::info!("[EMULATOR] self-heal: {serial} was manually stopped — not restarting");
        return;
    }
    let mut unclaimed = avds.iter().filter(|a| !a.running).map(|a| &a.name);
    let (Some(avd_name), None) = (unclaimed.next(), unclaimed.next()) else {
        log::warn!(
            "[EMULATOR] self-heal: {serial} killed but owning AVD is ambiguous — leaving it stopped"
        );
        return;
    };
    let avd_name = avd_name.clone();
    {
        let mut restarts = WEDGED_RESTARTS.lock();
        if restarts
            .get(&avd_name)
            .is_some_and(|last| last.elapsed() < WEDGED_RESTART_COOLDOWN)
        {
            log::warn!(
                "[EMULATOR] self-heal: {avd_name:?} wedged again within {}s of the last auto-restart — leaving stopped",
                WEDGED_RESTART_COOLDOWN.as_secs()
            );
            return;
        }
        restarts.insert(avd_name.clone(), std::time::Instant::now());
    }
    log::info!("[EMULATOR] self-heal: restarting {avd_name:?} (wedged serial {serial} killed)");
    if let Err(e) = start_avd(&avd_name).await {
        log::error!("[EMULATOR] self-heal: failed to restart {avd_name:?}: {e}");
    }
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
    let mut args: Vec<String> = [
        "-avd",
        name,
        "-no-window",
        "-gpu",
        "host",
        "-no-audio",
        "-no-boot-anim",
        "-no-snapshot-load",
        "-no-snapshot-save",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    // "Share host internet": pin the guest DNS to the host's actual resolvers.
    // Slirp picks DNS servers up at launch and keeps them forever, so a host
    // VPN/DNS change after launch leaves the guest with dead resolvers —
    // `-dns-server` is the only reliable lever (production images deny
    // `adb root`, so nothing can fix DNS at runtime).
    if share_host_internet_enabled() {
        let dns = host_dns_servers();
        log::info!(
            "[EMULATOR] share host internet: launching with -dns-server {}",
            dns.join(",")
        );
        args.push("-dns-server".to_string());
        args.push(dns.join(","));
    }
    for attempt in 0..2 {
        let mut child = silent_command(&emulator)
            .args(&args)
            .envs(build_command_env())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to start emulator: {e}"))?;
        match wait_for_early_exit(&mut child).await {
            EarlyExit::Running => return Ok(()),
            EarlyExit::Failed(detail) => {
                // A zombie emulator holding the AVD's .lock file makes a new
                // launch exit instantly with "already running" — kill the
                // holder and retry once (self-heal).
                if attempt == 0 && detail.contains("already running") && kill_avd_holder(name) {
                    log::info!(
                        "[EMULATOR] start_avd({name:?}): killed zombie holding the AVD lock — retrying"
                    );
                    continue;
                }
                return Err(format!("emulator failed to start: {detail}"));
            }
        }
    }
    Ok(())
}

/// How long to watch a freshly spawned emulator for an instant exit —
/// launch failures (AVD lock, missing image, bad flag) exit within ~1 s,
/// while a healthy emulator stays running.
const EARLY_EXIT_WINDOW: Duration = Duration::from_secs(3);

enum EarlyExit {
    /// Still running after the watch window — launch looks healthy.
    Running,
    /// Exited within the window; carries its captured stderr.
    Failed(String),
}

/// Poll the spawned emulator briefly; a healthy emulator stays alive while
/// fatal launch errors exit almost immediately with a reason on stderr.
async fn wait_for_early_exit(child: &mut tokio::process::Child) -> EarlyExit {
    let deadline = std::time::Instant::now() + EARLY_EXIT_WINDOW;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut stderr = String::new();
                if let Some(mut pipe) = child.stderr.take() {
                    use tokio::io::AsyncReadExt;
                    // The child already exited, so the pipe holds at most one
                    // buffer of data and can't deadlock on a full pipe.
                    let _ = pipe.read_to_string(&mut stderr).await;
                }
                let detail = stderr.trim();
                return EarlyExit::Failed(if detail.is_empty() {
                    format!("exited immediately with {status}")
                } else {
                    detail.lines().take(5).collect::<Vec<_>>().join(" | ")
                });
            }
            Ok(None) if std::time::Instant::now() < deadline => {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            Ok(None) => return EarlyExit::Running,
            Err(e) => {
                log::warn!("[EMULATOR] early-exit check failed: {e}");
                return EarlyExit::Running;
            }
        }
    }
}

/// Kill the emulator process running a specific AVD — identified by an
/// `-avd <name>` cmdline argument. Used when a zombie emulator holds the
/// AVD's `.lock` file and blocks a fresh launch.
fn kill_avd_holder(avd_name: &str) -> bool {
    use sysinfo::{ProcessRefreshKind, RefreshKind, System, UpdateKind};
    let Ok(sys) = System::new_with_specifics(
        RefreshKind::nothing().with_processes(
            ProcessRefreshKind::nothing()
                .with_cmd(UpdateKind::OnlyIfNotSet)
                .with_exe(UpdateKind::OnlyIfNotSet),
        ),
    ) else {
        return false;
    };
    for process in sys.processes().values() {
        let name = process.name().to_string_lossy().to_lowercase();
        let exe = process
            .exe()
            .and_then(|path| path.file_name())
            .map(|file| file.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !is_emulator_process(&name, &exe) {
            continue;
        }
        let owns_avd = process
            .cmd()
            .windows(2)
            .any(|pair| pair[0] == "-avd" && pair[1] == avd_name);
        if owns_avd {
            let pid = process.pid();
            if process.kill() {
                log::info!("[EMULATOR] killed process pid={pid} ({name}) holding AVD {avd_name:?}");
                return true;
            }
            log::warn!("[EMULATOR] found pid={pid} holding AVD {avd_name:?} but kill failed");
            return false;
        }
    }
    log::warn!("[EMULATOR] no emulator process holds AVD {avd_name:?} (stale lock file?)");
    false
}

/// Whether newly launched AVDs share the host's internet via `-dns-server`.
/// Mirrors the Live Preview "share host internet" option (default ON): the
/// option is stored per serial in the scrcpy manager, but the serial is
/// unknown at AVD launch time, so the latest written value acts as the
/// global preference.
static SHARE_HOST_INTERNET: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);

/// Update the launch-time internet-sharing preference (called when the
/// Live Preview options change).
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "enabled bool is semantically meaningful: true = launch AVDs with -dns-server"
)]
pub(crate) fn set_share_host_internet(enabled: bool) {
    SHARE_HOST_INTERNET.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

fn share_host_internet_enabled() -> bool {
    SHARE_HOST_INTERNET.load(std::sync::atomic::Ordering::Relaxed)
}

/// Public resolvers used when no host DNS server can be detected — still
/// routable through slirp, unlike a stale VPN-provided resolver.
const FALLBACK_DNS_SERVERS: [&str; 2] = ["8.8.8.8", "1.1.1.1"];

/// Up to 4 host DNS server addresses for `-dns-server`, falling back to
/// public resolvers when none can be detected.
fn host_dns_servers() -> Vec<String> {
    let dns = detect_host_dns_servers();
    if dns.is_empty() {
        FALLBACK_DNS_SERVERS
            .iter()
            .map(|s| (*s).to_string())
            .collect()
    } else {
        dns.into_iter().take(4).collect()
    }
}

/// Parse one candidate string as an IPv4 address (slirp only forwards IPv4
/// DNS).
fn parse_dns_server(candidate: &str) -> Option<String> {
    candidate
        .trim()
        .parse::<std::net::Ipv4Addr>()
        .ok()
        .map(|_| candidate.trim().to_string())
}

/// Detect the host's configured DNS servers on Windows via
/// `Get-DnsClientServerAddress` — locale-independent (unlike parsing
/// `ipconfig /all`, whose labels are translated).
#[cfg(windows)]
fn detect_host_dns_servers() -> Vec<String> {
    let powershell = std::path::Path::new("powershell");
    let output = mcp_common::process::command_output_with_timeout(
        powershell,
        &[
            "-NoProfile",
            "-Command",
            "(Get-DnsClientServerAddress -AddressFamily IPv4).ServerAddresses | Select-Object -Unique -First 4",
        ],
        Duration::from_secs(5),
    );
    let Some(output) = output else {
        log::warn!("[EMULATOR] host DNS detection timed out");
        return Vec::new();
    };
    let mut servers: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(parse_dns_server)
        .collect();
    servers.dedup();
    log::debug!("[EMULATOR] detected host DNS servers: {servers:?}");
    servers
}

/// Detect the host's configured DNS servers on POSIX systems from
/// `/etc/resolv.conf` `nameserver` entries.
#[cfg(not(windows))]
fn detect_host_dns_servers() -> Vec<String> {
    let mut servers: Vec<String> = std::fs::read_to_string("/etc/resolv.conf")
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            (fields.next() == Some("nameserver"))
                .then(|| fields.next().and_then(parse_dns_server))
                .flatten()
        })
        .collect();
    servers.dedup();
    log::debug!("[EMULATOR] detected host DNS servers: {servers:?}");
    servers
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

/// Whether a process looks like an Android emulator (QEMU or the
/// `emulator` launcher frontend).
fn is_emulator_process(name: &str, exe_name: &str) -> bool {
    name.contains("qemu")
        || exe_name.contains("qemu")
        || name.starts_with("emulator")
        || exe_name.starts_with("emulator")
}

/// PID of the process owning a TCP port as its LOCAL endpoint, parsed from
/// `netstat -ano`. QEMU binds the console port (serial number) and the adb
/// transport port (serial+1); the Windows listener may not show a LISTENING
/// row in `netstat -p tcp`, but the live adb/emulator connections appear as
/// ESTABLISHED with the port as the local address — the owner PID is the
/// emulator either way.
#[cfg(windows)]
fn pid_owning_tcp_port(port: u32) -> Option<u32> {
    // Live socket states that prove the PID currently owns the port —
    // TIME_WAIT etc. are excluded since their owner may already be gone.
    const LIVE_STATES: [&str; 3] = ["LISTENING", "ESTABLISHED", "CLOSE_WAIT"];
    let netstat = which::which("netstat").ok()?;
    let output = mcp_common::process::command_output_with_timeout(
        &netstat,
        &["-ano", "-p", "tcp"],
        Duration::from_secs(10),
    )?;
    let suffix = format!(":{port}");
    for live_state in LIVE_STATES {
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            // TCP row: proto, local addr, foreign addr, state, PID
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() == 5
                && cols[0] == "TCP"
                && cols[3] == live_state
                && cols[1].ends_with(&suffix)
                && let Ok(pid) = cols[4].parse()
            {
                return Some(pid);
            }
        }
    }
    None
}

/// POSIX variant via `lsof`.
#[cfg(not(windows))]
fn pid_owning_tcp_port(port: u32) -> Option<u32> {
    let lsof = which::which("lsof").ok()?;
    let spec = format!("-iTCP:{port}");
    let output = mcp_common::process::command_output_with_timeout(
        &lsof,
        &["-nP", &spec, "-sTCP:LISTEN", "-t"],
        Duration::from_secs(10),
    )?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()?
        .trim()
        .parse()
        .ok()
}

/// Force-kill a PID (`taskkill /F /T` kills the whole tree so QEMU helper
/// processes die with the launcher).
#[cfg(windows)]
fn kill_pid(pid: u32) -> Result<(), String> {
    let taskkill = which::which("taskkill").map_err(|e| format!("taskkill not found: {e}"))?;
    let pid_arg = pid.to_string();
    match mcp_common::process::command_output_with_timeout(
        &taskkill,
        &["/F", "/T", "/PID", &pid_arg],
        Duration::from_secs(10),
    ) {
        Some(output) if output.status.success() => Ok(()),
        Some(output) => Err(format!("taskkill exited with {}", output.status)),
        None => Err("taskkill timed out".to_string()),
    }
}

#[cfg(not(windows))]
fn kill_pid(pid: u32) -> Result<(), String> {
    let kill = which::which("kill").map_err(|e| format!("kill not found: {e}"))?;
    let pid_arg = pid.to_string();
    match mcp_common::process::command_output_with_timeout(
        &kill,
        &["-9", &pid_arg],
        Duration::from_secs(10),
    ) {
        Some(output) if output.status.success() => Ok(()),
        Some(output) => Err(format!("kill exited with {}", output.status)),
        None => Err("kill timed out".to_string()),
    }
}

/// Kill the emulator process itself.
///
/// Last resort for a wedged emulator: `emu kill` needs the QEMU console
/// socket, which a wedged emulator refuses, and `adb reboot -p` goes through
/// adbd, which hangs too — but adb still lists the device as `device`
/// because QEMU keeps its adb transport socket alive.
///
/// Lookup order:
/// 1. The process listening on the serial's adb port (`console_port + 1`) —
///    that's the socket adb uses, so the owner is the emulator by
///    construction. Works even when the launcher cmdline carries no `-port`.
/// 2. Fallback: scan cmdlines for an explicit `-port`/`-ports` argument.
fn kill_emulator_process(serial: &str) -> Result<(), String> {
    use sysinfo::{Pid, ProcessRefreshKind, RefreshKind, System, UpdateKind};
    let port: u32 = serial
        .strip_prefix("emulator-")
        .and_then(|num| num.parse().ok())
        .ok_or_else(|| format!("serial {serial:?} is not an emulator serial"))?;
    let Ok(sys) = System::new_with_specifics(
        RefreshKind::nothing().with_processes(
            ProcessRefreshKind::nothing()
                .with_cmd(UpdateKind::OnlyIfNotSet)
                .with_exe(UpdateKind::OnlyIfNotSet),
        ),
    ) else {
        return Err("failed to list processes".to_string());
    };
    // The adb transport socket (console_port + 1) survives a dead console —
    // its owner is the wedged emulator. Check the console port too in case
    // it still listens (e.g. wedged differently).
    for listened_port in [port + 1, port] {
        let Some(pid) = pid_owning_tcp_port(listened_port) else {
            continue;
        };
        if let Some(process) = sys.process(Pid::from_u32(pid)) {
            // Verify before killing — refuse to kill an unrelated process
            // that happens to squat on the port.
            let name = process.name().to_string_lossy().to_lowercase();
            let exe = process
                .exe()
                .and_then(|p| p.file_name())
                .map(|f| f.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if is_emulator_process(&name, &exe) {
                if process.kill() {
                    log::info!(
                        "[EMULATOR] {serial}: killed emulator process pid={pid} ({name}, owner of :{listened_port})"
                    );
                    return Ok(());
                }
                return Err(format!(
                    "emulator process pid={pid} owns :{listened_port} but kill failed"
                ));
            }
            log::warn!(
                "[EMULATOR] {serial}: pid={pid} owns :{listened_port} but is {name:?} — not an emulator, refusing to kill"
            );
        } else {
            // sysinfo can't see it (race or permissions) — the port evidence
            // is still conclusive: this PID is what adb calls `serial`.
            log::info!(
                "[EMULATOR] {serial}: killing pid={pid} owning :{listened_port} (process not visible to sysinfo)"
            );
            return kill_pid(pid);
        }
    }
    // Fallback: explicit `-port`/`-ports` cmdline match.
    for process in sys.processes().values() {
        let name = process.name().to_string_lossy().to_lowercase();
        let exe = process
            .exe()
            .and_then(|path| path.file_name())
            .map(|file| file.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !is_emulator_process(&name, &exe) {
            continue;
        }
        let owns_port = process.cmd().windows(2).any(|pair| {
            (pair[0] == "-port" || pair[0] == "-ports")
                && pair[1]
                    .to_string_lossy()
                    .split(',')
                    .any(|value| value.trim().parse::<u32>() == Ok(port))
        });
        if owns_port {
            if process.kill() {
                log::info!(
                    "[EMULATOR] {serial}: killed emulator process pid={} ({name}, -port match)",
                    process.pid()
                );
                return Ok(());
            }
            return Err(format!(
                "found emulator process pid={} but failed to kill it",
                process.pid()
            ));
        }
    }
    Err(format!(
        "no emulator process found for {serial} (checked :{}/{port} listeners and -port args)",
        port + 1
    ))
}

/// Stop a running emulator by its serial (e.g. "emulator-5554").
///
/// # Errors
///
/// Returns `Err` if the serial is invalid or the emu kill/adb command fails.
pub async fn stop_avd(serial: &str) -> Result<(), String> {
    log::info!("[EMULATOR] stop_avd(serial={serial:?})");
    // Record intent up-front: a concurrent cache refresh could classify
    // this serial as wedged mid-shutdown — the self-healer must not
    // restart an emulator the user just asked to stop.
    MANUALLY_STOPPED
        .lock()
        .insert(serial.to_string(), std::time::Instant::now());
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
            return Ok(());
        }
        let detail = String::from_utf8_lossy(&output.stderr);
        let detail = detail.trim();
        let emu_err = if detail.is_empty() {
            format!("emu kill failed: adb exited with {}", output.status)
        } else {
            format!("emu kill failed: {detail}")
        };
        // A refused/unreachable console means the emulator is wedged —
        // `emu kill` can never reach it. Fall back to killing the QEMU
        // process identified by its `-port` argument.
        log::warn!("[EMULATOR] {serial_owned}: {emu_err} — falling back to process kill");
        kill_emulator_process(&serial_owned).map_err(|e| format!("{emu_err}; process kill: {e}"))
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
    fn parse_key_value_parses_pairs_and_skips_comments() {
        let text = "# comment\n\ntag.id = google_apis\npath=C:\\avd\\Pixel_7.avd\nno-equals line\n";
        let map = parse_key_value(text);
        assert_eq!(map.get("tag.id").map(String::as_str), Some("google_apis"));
        assert_eq!(
            map.get("path").map(String::as_str),
            Some("C:\\avd\\Pixel_7.avd")
        );
        assert!(!map.contains_key("no-equals line"));
    }

    #[test]
    fn parse_key_value_empty_input() {
        assert!(parse_key_value("").is_empty());
        assert!(parse_key_value("# only a comment\n").is_empty());
    }

    #[test]
    fn android_release_label_known_levels() {
        assert_eq!(android_release_label("34"), "Android 14.0 (UpsideDownCake)");
        assert_eq!(
            android_release_label("35"),
            "Android 15.0 (VanillaIceCream)"
        );
        assert_eq!(android_release_label("36"), "Android 16.0 (Baklava)");
        assert_eq!(android_release_label("33"), "Android 13.0 (Tiramisu)");
    }

    #[test]
    fn android_release_label_extension_level() {
        // `target=android-36.1` / ApiLevel "36.1" — extension levels bump
        // the minor version of the release name.
        assert_eq!(android_release_label("36.1"), "Android 16.1 (Baklava)");
        assert_eq!(
            android_release_label("android-36.1"),
            "Android 16.1 (Baklava)"
        );
    }

    #[test]
    fn android_release_label_unknown_or_malformed() {
        assert_eq!(android_release_label("37"), "Android API 37");
        assert_eq!(android_release_label("junk"), "Android API junk");
        assert_eq!(android_release_label("android-99"), "Android API 99");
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
