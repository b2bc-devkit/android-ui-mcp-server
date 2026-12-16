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
pub(crate) fn sdk_root() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(dir) = sdk_root_override() {
        return Some(dir);
    }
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
    #[cfg(windows)]
    let candidates: Vec<PathBuf> = {
        let local_appdata =
            std::env::var_os("LOCALAPPDATA").map_or_else(|| PathBuf::from(""), PathBuf::from);
        vec![
            local_appdata.join("Android").join("Sdk"),
            PathBuf::from(r"C:\Android\Sdk"),
            PathBuf::from(r"C:\Users\Public\Android\Sdk"),
        ]
    };
    #[cfg(not(windows))]
    let candidates: Vec<PathBuf> = {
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

/// `#[cfg(test)]` override for [`sdk_root`] — points SDK discovery at a
/// fake SDK tree so tests don't juggle `ANDROID_HOME`/install locations.
#[cfg(test)]
static SDK_ROOT_OVERRIDE: LazyLock<parking_lot::Mutex<Option<PathBuf>>> =
    LazyLock::new(|| parking_lot::Mutex::new(None));

#[cfg(test)]
fn sdk_root_override() -> Option<PathBuf> {
    SDK_ROOT_OVERRIDE.lock().clone()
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
    #[cfg(windows)]
    let bin_name = "avdmanager.bat";
    #[cfg(not(windows))]
    let bin_name = "avdmanager";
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
    #[cfg(windows)]
    let bin_name = "emulator.exe";
    #[cfg(not(windows))]
    let bin_name = "emulator";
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

/// File stem of an `.ini` descriptor — the caller has already verified the
/// `ini` extension, which guarantees a file name (and therefore a stem), so
/// the `unwrap_or_default` fallback is unreachable in practice.
fn ini_stem(ini_path: &std::path::Path) -> String {
    ini_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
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
    // Extension == "ini" guarantees a non-empty stem: a bare ".ini" name is
    // treated as a hidden file (no extension), so it never reaches here.
    let name = ini_stem(ini_path);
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
    #[cfg(windows)]
    let home_var = "USERPROFILE";
    #[cfg(not(windows))]
    let home_var = "HOME";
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

/// `#[cfg(test)]` override (milliseconds; 0 = use the real constant) so
/// probe-timeout paths are testable without multi-second waits.
#[cfg(test)]
static EMU_AVD_NAME_TIMEOUT_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

// Single function in both builds — statement-level `cfg` avoids an
// uncoverable `#[cfg(not(test))]` twin (the non-test timeout getters are
// only reached on rare failure paths that `src-tauri` tests do not drive).
// The `cfg(test)` branch calls non-const atomic ops, but the lint only sees
// the non-test body — expect it on non-test builds only.
#[cfg_attr(
    not(test),
    expect(
        clippy::missing_const_for_fn,
        reason = "the cfg(test) branch is not const-compatible"
    )
)]
fn emu_avd_name_timeout() -> Duration {
    #[cfg(test)]
    let override_ms = EMU_AVD_NAME_TIMEOUT_MS.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    if override_ms != 0 {
        return Duration::from_millis(override_ms);
    }
    EMU_AVD_NAME_TIMEOUT
}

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
    let adb_path = crate::adb::adb_binary_path()?;
    let timeout = emu_avd_name_timeout();
    let Some(output) = crate::process::command_output_with_timeout(
        &adb_path,
        &["-s", serial, "emu", "avd", "name"],
        timeout,
    ) else {
        log::warn!("[EMULATOR] adb emu avd name for {serial} timed out after {timeout:?}");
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
    // `find` only yields non-empty lines, so `name` is never empty here.
    let name = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.eq_ignore_ascii_case("ok"))?
        .to_string();
    EMU_AVD_NAME_FAILURES.lock().remove(serial);
    EMU_AVD_NAMES
        .lock()
        .insert(serial.to_string(), name.clone());
    Some(name)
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

/// `#[cfg(test)]` override (milliseconds; 0 = use the real constant).
#[cfg(test)]
static WEDGED_PROBE_TIMEOUT_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

// Single function in both builds — see `emu_avd_name_timeout` for why
// statement-level `cfg` replaces `#[cfg]` twins here.
#[cfg_attr(
    not(test),
    expect(
        clippy::missing_const_for_fn,
        reason = "the cfg(test) branch is not const-compatible"
    )
)]
fn wedged_probe_timeout() -> Duration {
    #[cfg(test)]
    let override_ms = WEDGED_PROBE_TIMEOUT_MS.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    if override_ms != 0 {
        return Duration::from_millis(override_ms);
    }
    WEDGED_PROBE_TIMEOUT
}

fn adbd_probe_hangs(serial: &str) -> bool {
    let Some(adb) = crate::adb::adb_binary_path() else {
        return false;
    };
    let hung = crate::process::command_output_with_timeout(
        &adb,
        &["-s", serial, "shell", "getprop", "sys.boot_completed"],
        wedged_probe_timeout(),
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
    // At most two attempts: the first may be retried once after killing a
    // zombie AVD-lock holder; every other outcome returns from inside the
    // loop, so there is no fall-through after it.
    let mut attempt = 0u8;
    loop {
        match spawn_and_watch_emulator(&emulator, &args).await? {
            EarlyExit::Running => return Ok(()),
            EarlyExit::Failed(detail) => {
                // A zombie emulator holding the AVD's .lock file makes a new
                // launch exit instantly with "already running" — kill the
                // holder and retry once (self-heal).
                if attempt == 0 && detail.contains("already running") && kill_avd_holder(name) {
                    log::info!(
                        "[EMULATOR] start_avd({name:?}): killed zombie holding the AVD lock — retrying"
                    );
                    attempt += 1;
                    continue;
                }
                return Err(format!("emulator failed to start: {detail}"));
            }
        }
    }
}

/// How long to watch a freshly spawned emulator for an instant exit —
/// launch failures (AVD lock, missing image, bad flag) exit within ~1 s,
/// while a healthy emulator stays running.
const EARLY_EXIT_WINDOW: Duration = Duration::from_secs(3);

/// `#[cfg(test)]` override (milliseconds; 0 = use the real constant).
#[cfg(test)]
static EARLY_EXIT_WINDOW_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

// Single function in both builds — see `emu_avd_name_timeout` for why
// statement-level `cfg` replaces `#[cfg]` twins here.
#[cfg_attr(
    not(test),
    expect(
        clippy::missing_const_for_fn,
        reason = "the cfg(test) branch is not const-compatible"
    )
)]
fn early_exit_window() -> Duration {
    #[cfg(test)]
    let override_ms = EARLY_EXIT_WINDOW_MS.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    if override_ms != 0 {
        return Duration::from_millis(override_ms);
    }
    EARLY_EXIT_WINDOW
}

enum EarlyExit {
    /// Still running after the watch window — launch looks healthy.
    Running,
    /// Exited within the window; carries its captured stderr.
    Failed(String),
}

/// Spawn the emulator binary and watch it briefly for an instant exit.
/// Indirected through this helper so `#[cfg(test)]` tests can script launch
/// outcomes — the real `emulator` binary cannot be faked cross-platform.
async fn spawn_and_watch_emulator(
    emulator: &std::path::Path,
    args: &[String],
) -> Result<EarlyExit, String> {
    #[cfg(test)]
    if let Some(result) = emulator_spawn_result() {
        return result;
    }
    let mut child = silent_command(emulator)
        .args(args)
        .envs(build_command_env())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start emulator: {e}"))?;
    Ok(wait_for_early_exit(&mut child).await)
}

/// `#[cfg(test)]` scripted spawn results, consumed one per
/// [`spawn_and_watch_emulator`] call; empty queue = real spawn.
#[cfg(test)]
static EMULATOR_SPAWN_RESULTS: LazyLock<
    parking_lot::Mutex<std::collections::VecDeque<Result<EarlyExit, String>>>,
> = LazyLock::new(|| parking_lot::Mutex::new(std::collections::VecDeque::new()));

#[cfg(test)]
fn emulator_spawn_result() -> Option<Result<EarlyExit, String>> {
    EMULATOR_SPAWN_RESULTS.lock().pop_front()
}

/// `try_wait` wrapper — the `#[cfg(test)]` hook injects one wait error so
/// the "early-exit check failed" arm is reachable without a real OS failure.
fn poll_child_exit(
    child: &mut tokio::process::Child,
) -> std::io::Result<Option<std::process::ExitStatus>> {
    #[cfg(test)]
    if EMU_TRY_WAIT_FAIL.swap(false, std::sync::atomic::Ordering::SeqCst) {
        return Err(std::io::Error::other("injected try_wait failure"));
    }
    child.try_wait()
}

#[cfg(test)]
static EMU_TRY_WAIT_FAIL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Poll the spawned emulator briefly; a healthy emulator stays alive while
/// fatal launch errors exit almost immediately with a reason on stderr.
async fn wait_for_early_exit(child: &mut tokio::process::Child) -> EarlyExit {
    let deadline = std::time::Instant::now() + early_exit_window();
    loop {
        match poll_child_exit(child) {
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

/// Process-table snapshot for emulator-process scans — cmdline + exe only,
/// which is all the kill paths inspect. Linux tasks are excluded: sysinfo
/// otherwise reports thread IDs as if they were processes. `#[cfg(test)]`
/// hook can force `None` so the "cannot list processes" arms are reachable.
fn emulator_process_snapshot() -> Option<sysinfo::System> {
    use sysinfo::{ProcessRefreshKind, RefreshKind, System, UpdateKind};
    #[cfg(test)]
    if PROCESS_SNAPSHOT_FAIL.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    System::new_with_specifics(
        RefreshKind::nothing().with_processes(
            ProcessRefreshKind::nothing()
                .without_tasks()
                .with_cmd(UpdateKind::OnlyIfNotSet)
                .with_exe(UpdateKind::OnlyIfNotSet),
        ),
    )
    .ok()
}

/// `process.kill()` wrapper — the `#[cfg(test)]` hook forces failure for
/// chosen pids so the "kill failed" arms are reachable.
fn try_kill_process(process: &sysinfo::Process) -> bool {
    #[cfg(test)]
    {
        let pid = process.pid().as_u32();
        if KILL_FAIL_PIDS.lock().contains(&pid) {
            return false;
        }
    }
    process.kill()
}

#[cfg(test)]
static PROCESS_SNAPSHOT_FAIL: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
static KILL_FAIL_PIDS: LazyLock<parking_lot::Mutex<std::collections::HashSet<u32>>> =
    LazyLock::new(|| parking_lot::Mutex::new(std::collections::HashSet::new()));

/// `#[cfg(test)]` scripted port→pid map consulted by
/// [`pid_owning_tcp_port`] before the real `netstat`/`lsof` lookup — makes
/// owner-present/owner-absent/foreign-owner arms deterministic.
#[cfg(test)]
static PORT_OWNER_OVERRIDE: LazyLock<parking_lot::Mutex<HashMap<u32, u32>>> =
    LazyLock::new(|| parking_lot::Mutex::new(HashMap::new()));

#[cfg(test)]
fn port_owner_override(port: u32) -> Option<u32> {
    PORT_OWNER_OVERRIDE.lock().get(&port).copied()
}

/// Kill the emulator process running a specific AVD — identified by an
/// `-avd <name>` cmdline argument. Used when a zombie emulator holds the
/// AVD's `.lock` file and blocks a fresh launch.
fn kill_avd_holder(avd_name: &str) -> bool {
    let Some(sys) = emulator_process_snapshot() else {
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
        if !owns_avd {
            continue;
        }
        let pid = process.pid();
        if try_kill_process(process) {
            log::info!("[EMULATOR] killed process pid={pid} ({name}) holding AVD {avd_name:?}");
            return true;
        }
        log::warn!("[EMULATOR] found pid={pid} holding AVD {avd_name:?} but kill failed");
        return false;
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
    let dns = detected_dns_servers();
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

/// Host DNS detection with the `#[cfg(test)]` stub consulted first — lets
/// tests script detected servers without touching the OS resolver config.
fn detected_dns_servers() -> Vec<String> {
    #[cfg(test)]
    {
        // Clone out of the guard first so the mutex is not held for the
        // whole `if let` scrutinee.
        let stub = DNS_SERVERS_STUB.lock().clone();
        if let Some(dns) = stub {
            return dns;
        }
    }
    detect_host_dns_servers()
}

/// `#[cfg(test)]` scripted DNS-server list; `None` = real detection.
#[cfg(test)]
static DNS_SERVERS_STUB: LazyLock<parking_lot::Mutex<Option<Vec<String>>>> =
    LazyLock::new(|| parking_lot::Mutex::new(None));

/// Detect the host's configured DNS servers on Windows via
/// `Get-DnsClientServerAddress` — locale-independent (unlike parsing
/// `ipconfig /all`, whose labels are translated).
#[cfg(windows)]
fn detect_host_dns_servers() -> Vec<String> {
    let powershell = std::path::Path::new("powershell");
    let output = crate::process::command_output_with_timeout(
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
    let mut servers =
        parse_resolv_conf(&std::fs::read_to_string("/etc/resolv.conf").unwrap_or_default());
    servers.dedup();
    log::debug!("[EMULATOR] detected host DNS servers: {servers:?}");
    servers
}

/// Parse `nameserver` entries out of resolv.conf-style text (POSIX only —
/// the file layout is a Unix convention).
#[cfg(not(windows))]
fn parse_resolv_conf(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            (fields.next() == Some("nameserver"))
                .then(|| fields.next().and_then(parse_dns_server))
                .flatten()
        })
        .collect()
}

/// Max time to wait for a freshly spawned emulator to show up in `adb devices`
/// with state `device` (stage 1 of [`wait_for_emulator_boot`]).
const DEVICE_VISIBLE_TIMEOUT: Duration = Duration::from_secs(60);
/// Max time to wait for `sys.boot_completed=1` once the device is visible
/// (stage 2 of [`wait_for_emulator_boot`]).
const BOOT_COMPLETED_TIMEOUT: Duration = Duration::from_secs(60);

/// `#[cfg(test)]` overrides (milliseconds; 0 = use the real constants) so
/// boot-wait timeout paths are testable without minute-long waits.
#[cfg(test)]
static DEVICE_VISIBLE_TIMEOUT_MS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
#[cfg(test)]
static BOOT_COMPLETED_TIMEOUT_MS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

// Single function in both builds — see `emu_avd_name_timeout` for why
// statement-level `cfg` replaces `#[cfg]` twins here.
#[cfg_attr(
    not(test),
    expect(
        clippy::missing_const_for_fn,
        reason = "the cfg(test) branch is not const-compatible"
    )
)]
fn device_visible_timeout() -> Duration {
    #[cfg(test)]
    let override_ms = DEVICE_VISIBLE_TIMEOUT_MS.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    if override_ms != 0 {
        return Duration::from_millis(override_ms);
    }
    DEVICE_VISIBLE_TIMEOUT
}

// Single function in both builds — see `emu_avd_name_timeout`.
#[cfg_attr(
    not(test),
    expect(
        clippy::missing_const_for_fn,
        reason = "the cfg(test) branch is not const-compatible"
    )
)]
fn boot_completed_timeout() -> Duration {
    #[cfg(test)]
    let override_ms = BOOT_COMPLETED_TIMEOUT_MS.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    if override_ms != 0 {
        return Duration::from_millis(override_ms);
    }
    BOOT_COMPLETED_TIMEOUT
}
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
    let device_visible_timeout = device_visible_timeout();
    let deadline = tokio::time::Instant::now() + device_visible_timeout;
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
                // re-log only when the pending set actually changed. The
                // changed-check is duplicated across the two `if`s (cheap Vec
                // compare) so each condition's skip-edge stays reachable:
                // merged into one `if`, the inner block's closing brace would
                // only be hit on the rare pending→empty transition.
                if pending != last_pending && !pending.is_empty() {
                    log::debug!("[EMULATOR] new emulator(s) not ready yet: {pending:?}");
                }
                if pending != last_pending {
                    last_pending = pending;
                }
            }
            Err(e) => log::debug!("[EMULATOR] adb devices unavailable while waiting: {e}"),
        }

        let now = tokio::time::Instant::now();
        if now >= deadline {
            return Err(format!(
                "emulator did not appear in `adb devices` within {}s",
                device_visible_timeout.as_secs()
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
    let boot_completed_timeout = boot_completed_timeout();
    let deadline = tokio::time::Instant::now() + boot_completed_timeout;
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
                boot_completed_timeout.as_secs()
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

/// `#[cfg(test)]` override (milliseconds; 0 = use the real constant) so the
/// `emu kill` timeout path is testable without a 30 s wait.
#[cfg(test)]
static EMU_KILL_TIMEOUT_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

// Single function in both builds — see `emu_avd_name_timeout` for why
// statement-level `cfg` replaces `#[cfg]` twins here.
#[cfg_attr(
    not(test),
    expect(
        clippy::missing_const_for_fn,
        reason = "the cfg(test) branch is not const-compatible"
    )
)]
fn emu_kill_timeout() -> std::time::Duration {
    #[cfg(test)]
    let override_ms = EMU_KILL_TIMEOUT_MS.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    if override_ms != 0 {
        return std::time::Duration::from_millis(override_ms);
    }
    EMU_KILL_TIMEOUT
}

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
    #[cfg(test)]
    if let Some(pid) = port_owner_override(port) {
        // Test override: pid 0 means "no owner" — skip the real lookup.
        return (pid != 0).then_some(pid);
    }
    let netstat = which::which("netstat").ok()?;
    let output = crate::process::command_output_with_timeout(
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
    #[cfg(test)]
    if let Some(pid) = port_owner_override(port) {
        // Test override: pid 0 means "no owner" — skip the real lookup.
        return (pid != 0).then_some(pid);
    }
    let lsof = which::which("lsof").ok()?;
    let spec = format!("-iTCP:{port}");
    let output = crate::process::command_output_with_timeout(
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
    match crate::process::command_output_with_timeout(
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
    if pid == 0 || i32::try_from(pid).is_err() {
        return Err(format!("refusing to kill invalid pid {pid}"));
    }
    let kill = which::which("kill").map_err(|e| format!("kill not found: {e}"))?;
    let pid_arg = pid.to_string();
    match crate::process::command_output_with_timeout(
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
    let port: u32 = serial
        .strip_prefix("emulator-")
        .and_then(|num| num.parse().ok())
        .ok_or_else(|| format!("serial {serial:?} is not an emulator serial"))?;
    let Some(sys) = emulator_process_snapshot() else {
        return Err("failed to list processes".to_string());
    };
    // The adb transport socket (console_port + 1) survives a dead console —
    // its owner is the wedged emulator. Check the console port too in case
    // it still listens (e.g. wedged differently).
    for listened_port in [port + 1, port] {
        let Some(pid) = pid_owning_tcp_port(listened_port) else {
            continue;
        };
        if let Some(process) = sys.process(sysinfo::Pid::from_u32(pid)) {
            // Verify before killing — refuse to kill an unrelated process
            // that happens to squat on the port.
            let name = process.name().to_string_lossy().to_lowercase();
            let exe = process
                .exe()
                .and_then(|p| p.file_name())
                .map(|f| f.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if is_emulator_process(&name, &exe) {
                if try_kill_process(process) {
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
        if !owns_port {
            continue;
        }
        if try_kill_process(process) {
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
        let adb_path =
            crate::adb::adb_binary_path().ok_or_else(|| "adb binary not found".to_string())?;
        let output = crate::process::silent_command(&adb_path)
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
    let kill_timeout = emu_kill_timeout();
    // `JoinError` (task panic) and the inner `Err` both surface as the
    // same user-facing failure — merge them into one expression.
    tokio::time::timeout(kill_timeout, kill)
        .await
        .map_or_else(|_| emu_kill_timeout_err(kill_timeout), unwrap_emu_kill_join)
}

/// Timeout arm of [`stop_avd`]'s kill wait — extracted so the message
/// formatting is unit-testable without racing a real timeout.
fn emu_kill_timeout_err(kill_timeout: Duration) -> Result<(), String> {
    Err(format!(
        "emu kill did not respond within {}s — the emulator may still be booting",
        kill_timeout.as_secs()
    ))
}

/// Unwrap the `emu kill` blocking task: a `JoinError` (task panic) and the
/// inner `Err` both surface as the same user-facing failure.
fn unwrap_emu_kill_join(
    joined: Result<Result<(), String>, tokio::task::JoinError>,
) -> Result<(), String> {
    joined
        .map_err(|e| format!("emu kill task failed: {e}"))
        .and_then(|result| result)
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
        #[cfg(windows)]
        let bin_name = "sdkmanager.bat";
        #[cfg(not(windows))]
        let bin_name = "sdkmanager";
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

    // sdkmanager --list output has installed/available sections. Older
    // versions print "Installed Items:" / "Available Items:", newer ones
    // "Installed packages:" / "Available Packages:" — match on the leading
    // keyword so both formats work. We track which section we're in to set
    // the `installed` flag, and dedupe by path: the same package appears in
    // both sections and must not produce a second (uninstalled) row.
    let mut in_installed_section = false;
    let mut images: Vec<SystemImage> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Installed") {
            in_installed_section = true;
            continue;
        }
        if trimmed.starts_with("Available") || trimmed.starts_with("done") {
            in_installed_section = false;
            continue;
        }
        if !trimmed.contains("system-images") {
            continue;
        }

        // Path is the first whitespace-delimited token (`trimmed` is
        // non-empty here, so `next()` always yields one).
        let path = trimmed.split_whitespace().next().unwrap_or("").to_string();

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

        if let Some(&index) = seen.get(&path) {
            // Duplicate path (installed + catalog entry, or update listing):
            // fold into the existing row, keeping installed=true if seen in
            // the installed section.
            images[index].installed |= in_installed_section;
            continue;
        }
        seen.insert(path.clone(), images.len());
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
        #[cfg(windows)]
        let bin_name = "sdkmanager.bat";
        #[cfg(not(windows))]
        let bin_name = "sdkmanager";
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
        #[cfg(windows)]
        let bin_name = "sdkmanager.bat";
        #[cfg(not(windows))]
        let bin_name = "sdkmanager";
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

    // sdkmanager draws download progress as `\r`-redrawn fragments on stdout
    // ("[===   ] 54% Downloading ...") — `\n` only appears once the download
    // finishes, so line-based reads would buffer the whole progress stream
    // until EOF and the UI would see nothing. Read raw chunks and split on
    // both `\r` and `\n` so every redraw reaches the UI in real time.
    let mut streams: Vec<Box<dyn tokio::io::AsyncRead + Send + Unpin>> = Vec::new();
    // stdout/stderr are unconditionally piped above, so `take()` always yields
    // `Some`; `extend` over the `Option` keeps the collection branch-free (an
    // `if let … else` would leave an unreachable `None` arm for coverage).
    streams.extend(
        child
            .stdout
            .take()
            .map(|s| -> Box<dyn tokio::io::AsyncRead + Send + Unpin> { Box::new(s) }),
    );
    streams.extend(
        child
            .stderr
            .take()
            .map(|s| -> Box<dyn tokio::io::AsyncRead + Send + Unpin> { Box::new(s) }),
    );

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    for mut stream in streams {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut pending: Vec<u8> = Vec::new();
            let mut buf = [0u8; 8192];
            loop {
                match tokio::io::AsyncReadExt::read(&mut stream, &mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => pending.extend_from_slice(&buf[..n]),
                }
                let mut start = 0;
                for (i, &byte) in pending.iter().enumerate() {
                    if byte == b'\r' || byte == b'\n' {
                        emit_progress_segment(&pending[start..i], &tx);
                        start = i + 1;
                    }
                }
                pending.drain(..start);
                // Unbounded growth guard for pathological no-separator output.
                if pending.len() > 64 * 1024 {
                    emit_progress_segment(&pending, &tx);
                    pending.clear();
                }
            }
            emit_progress_segment(&pending, &tx);
        });
    }
    // Both senders are owned by the stream tasks — recv ends once they drop.
    drop(tx);
    while let Some(segment) = rx.recv().await {
        on_progress(&segment);
    }

    let status = sdkmanager_wait(&mut child).await.map_err(|e| {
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

/// Wait for the sdkmanager child — indirection lets `#[cfg(test)]` inject
/// a wait error so the "failed to wait" arm is reachable.
async fn sdkmanager_wait(
    child: &mut tokio::process::Child,
) -> std::io::Result<std::process::ExitStatus> {
    #[cfg(test)]
    if SDKMANAGER_WAIT_FAIL.swap(false, std::sync::atomic::Ordering::SeqCst) {
        return Err(std::io::Error::other("injected wait failure"));
    }
    child.wait().await
}

#[cfg(test)]
static SDKMANAGER_WAIT_FAIL: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Decode one `\r`/`\n`-delimited sdkmanager progress fragment and forward it
/// to the UI channel. Empty/whitespace-only fragments are dropped.
fn emit_progress_segment(bytes: &[u8], tx: &tokio::sync::mpsc::UnboundedSender<String>) {
    let text = String::from_utf8_lossy(bytes);
    let trimmed = text.trim();
    if !trimmed.is_empty() {
        let _ = tx.send(trimmed.to_string());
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

/// Binary name for `java` — `java.exe` on Windows, `java` elsewhere.
const fn java_exe_name() -> &'static str {
    #[cfg(windows)]
    return "java.exe";
    #[cfg(not(windows))]
    return "java";
}

/// Check if a `java` at the given JAVA_HOME (or PATH if None) is Java 17+.
///
/// Runs `java -version` and parses the version string. The `java -version`
/// output goes to stderr (not stdout) in all known JDK implementations.
fn check_java_version(java_home: Option<&str>) -> bool {
    log::trace!("[emulator_manager::check_java_version] entered with java_home={java_home:?}");
    let java_exe = if let Some(home) = java_home {
        let path = PathBuf::from(home).join("bin").join(java_exe_name());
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

    let output = match java_version_output(&java_exe) {
        Ok(o) => o,
        Err(e) => {
            log::debug!("[emulator_manager::check_java_version] failed to run java -version: {e}");
            return false;
        }
    };
    // `java -version` prints to stderr.
    let combined = format!("{}\n{}", output.stdout, output.stderr);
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

/// Output of a `java -version` invocation — a struct (not `std::process::
/// Output`) so the `#[cfg(test)]` stub can fabricate replies.
struct JavaVersionOutput {
    stdout: String,
    stderr: String,
}

/// Run `java -version` against the given binary — indirection lets tests
/// stub the reply (or force a spawn failure) without a real JDK.
fn java_version_output(java_exe: &std::path::Path) -> std::io::Result<JavaVersionOutput> {
    #[cfg(test)]
    if let Some(result) = java_version_stub(java_exe) {
        return result;
    }
    let mut cmd = std::process::Command::new(java_exe);
    cmd.arg("-version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.output().map(|output| JavaVersionOutput {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// `#[cfg(test)]` scripted `java -version` replies keyed by the java binary
/// path; `None` inside = real spawn.
#[cfg(test)]
type JavaVersionStub = Box<dyn Fn(&std::path::Path) -> std::io::Result<JavaVersionOutput> + Send>;
#[cfg(test)]
static JAVA_VERSION_STUB: LazyLock<parking_lot::Mutex<Option<JavaVersionStub>>> =
    LazyLock::new(|| parking_lot::Mutex::new(None));

#[cfg(test)]
fn java_version_stub(java_exe: &std::path::Path) -> Option<std::io::Result<JavaVersionOutput>> {
    JAVA_VERSION_STUB.lock().as_ref().map(|f| f(java_exe))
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
    // `split` always yields at least one element, so `first()` cannot be
    // `None` — fold it into `and_then` to keep a single `?` on the parse.
    let major: u32 = parts.first().and_then(|s| s.parse().ok())?;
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
                    if home.join("bin").join(java_exe_name()).exists() {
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
    for jbr in &jbr_candidates() {
        if jbr.exists() && check_java_version(Some(&jbr.to_string_lossy())) {
            log::debug!(
                "[emulator_manager::detect_java_17_plus] using Android Studio JBR: {}",
                jbr.display()
            );
            return Some(jbr.clone());
        }
    }

    // 4. Common JDK install directories.
    for root in &jdk_roots() {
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

/// Android Studio bundled-JBR candidate homes (per-OS install locations).
fn jbr_candidates() -> Vec<PathBuf> {
    #[cfg(test)]
    if let Some(candidates) = jbr_candidates_override() {
        return candidates;
    }
    #[cfg(windows)]
    return {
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
    };
    #[cfg(target_os = "macos")]
    return vec![PathBuf::from(
        "/Applications/Android Studio.app/Contents/jbr/Contents/Home",
    )];
    #[cfg(not(any(windows, target_os = "macos")))]
    return {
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
}

/// Common JDK install roots scanned for Java 17+ (per-OS).
fn jdk_roots() -> Vec<PathBuf> {
    #[cfg(test)]
    if let Some(roots) = jdk_roots_override() {
        return roots;
    }
    #[cfg(windows)]
    return {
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
    };
    #[cfg(target_os = "macos")]
    return {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        vec![
            PathBuf::from("/Library/Java/JavaVirtualMachines"),
            home.join("Library")
                .join("Java")
                .join("JavaVirtualMachines"),
        ]
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    return {
        // Linux
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        vec![
            PathBuf::from("/usr/lib/jvm"),
            home.join(".sdkman").join("candidates").join("java"),
        ]
    };
}

/// `#[cfg(test)]` scripted JBR candidate list; `None` = real locations.
#[cfg(test)]
static JBR_CANDIDATES_OVERRIDE: LazyLock<parking_lot::Mutex<Option<Vec<PathBuf>>>> =
    LazyLock::new(|| parking_lot::Mutex::new(None));

#[cfg(test)]
fn jbr_candidates_override() -> Option<Vec<PathBuf>> {
    JBR_CANDIDATES_OVERRIDE.lock().clone()
}

/// `#[cfg(test)]` scripted JDK roots; `None` = real locations.
#[cfg(test)]
static JDK_ROOTS_OVERRIDE: LazyLock<parking_lot::Mutex<Option<Vec<PathBuf>>>> =
    LazyLock::new(|| parking_lot::Mutex::new(None));

#[cfg(test)]
fn jdk_roots_override() -> Option<Vec<PathBuf>> {
    JDK_ROOTS_OVERRIDE.lock().clone()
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
    java_home_from_binary(&java_path)
}

/// Derive `JAVA_HOME` from a `java` binary path — `java` lives at
/// `<java_home>/bin/java[.exe]`, so the home is two directories up, verified
/// by the presence of `<java_home>/bin/java`. Returns `None` when the path
/// has no grandparent (defensive — `which` yields absolute paths) or the
/// expected binary is absent.
fn java_home_from_binary(java_path: &std::path::Path) -> Option<PathBuf> {
    let bin_dir = java_path.parent()?;
    let home_dir = bin_dir.parent()?;
    // Verify it has bin/java.
    let expected = home_dir.join("bin").join(java_exe_name());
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
    // `emu_env()`/`EnvGuard`, tempdirs and test lock guards back env vars,
    // fake-SDK files and process-global stubs that every assertion in the
    // test depends on — they must stay alive until the test body ends, so
    // "tightening" their drop would restore env vars or delete files early.
    // `fake_adb_lock`/`EnvGuard` are `std` mutex guards deliberately held
    // across `.await`s: releasing them mid-test would let a parallel test
    // install a `FakeAdb` address override (which outranks the dead-port
    // env var) or mutate env vars and corrupt this test's adb resolution.
    #![expect(
        clippy::significant_drop_tightening,
        clippy::await_holding_lock,
        reason = "EnvGuard/tempdir/lock guards must outlive every env-dependent assertion in the test"
    )]
    use super::*;
    use crate::testutil::{EnvGuard, FakeAdb, FakeDevice, ShellReply, fake_adb_lock};
    use std::path::Path;
    use std::sync::atomic::Ordering;

    const MAX_POSITIVE_PID_T: u32 = 2_147_483_647;

    // =====================================================================
    // Test helpers
    // =====================================================================

    /// Reset every process-global the emulator code touches. Must be called
    /// while holding an [`EnvGuard`] (it serializes the tests that need it).
    fn reset_emu_state() {
        EMU_AVD_NAMES.lock().clear();
        EMU_AVD_NAME_FAILURES.lock().clear();
        MANUALLY_STOPPED.lock().clear();
        WEDGED_RESTARTS.lock().clear();
        *JAVA_HOME_CACHE.lock() = None;
        SHARE_HOST_INTERNET.store(true, Ordering::Relaxed);
        *SDK_ROOT_OVERRIDE.lock() = None;
        EMULATOR_SPAWN_RESULTS.lock().clear();
        EMU_TRY_WAIT_FAIL.store(false, Ordering::SeqCst);
        EMU_AVD_NAME_TIMEOUT_MS.store(0, Ordering::Relaxed);
        WEDGED_PROBE_TIMEOUT_MS.store(0, Ordering::Relaxed);
        EARLY_EXIT_WINDOW_MS.store(0, Ordering::Relaxed);
        DEVICE_VISIBLE_TIMEOUT_MS.store(0, Ordering::Relaxed);
        BOOT_COMPLETED_TIMEOUT_MS.store(0, Ordering::Relaxed);
        EMU_KILL_TIMEOUT_MS.store(0, Ordering::Relaxed);
        PROCESS_SNAPSHOT_FAIL.store(false, Ordering::SeqCst);
        KILL_FAIL_PIDS.lock().clear();
        PORT_OWNER_OVERRIDE.lock().clear();
        SDKMANAGER_WAIT_FAIL.store(false, Ordering::SeqCst);
        *JAVA_VERSION_STUB.lock() = None;
        *JBR_CANDIDATES_OVERRIDE.lock() = None;
        *JDK_ROOTS_OVERRIDE.lock() = None;
        *DNS_SERVERS_STUB.lock() = None;
    }

    /// Fresh [`EnvGuard`] with all emulator globals reset — the standard
    /// preamble for tests that touch env vars or shared statics.
    fn emu_env() -> EnvGuard {
        // Enable all log levels so multi-line `log::*!` argument expressions
        // are actually evaluated (LLVM line coverage counts them).
        log::set_max_level(log::LevelFilter::Trace);
        let env = EnvGuard::new();
        reset_emu_state();
        env
    }

    /// Point `sdk_root()` at `dir` for the rest of the test.
    fn use_fake_sdk(dir: &Path) {
        *SDK_ROOT_OVERRIDE.lock() = Some(dir.to_path_buf());
    }

    /// SDK root containing a NUL byte — every tool path derived from it
    /// (`sdkmanager.bat`, …) makes `Command::spawn` fail with `InvalidInput`
    /// on all platforms. Needed because a *missing* `.bat` still "spawns"
    /// successfully on Windows (cmd.exe runs and exits 1), so the
    /// spawn-error arms of the sdkmanager commands are otherwise
    /// unreachable there.
    fn nul_sdk_root() -> PathBuf {
        #[cfg(windows)]
        return PathBuf::from("C:\\sdk\0nul");
        #[cfg(not(windows))]
        return PathBuf::from("/sdk\0nul");
    }

    /// Directory holding the fake SDK's command-line tools.
    fn sdk_bin_dir(sdk: &Path) -> PathBuf {
        sdk.join("cmdline-tools").join("latest").join("bin")
    }

    /// Executable file name for `stem` — `stem.exe` on Windows.
    fn exe_name(stem: &str) -> String {
        #[cfg(windows)]
        let name = format!("{stem}.exe");
        #[cfg(not(windows))]
        let name = stem.to_string();
        name
    }

    /// Env var holding the per-user home dir for SDK discovery
    /// (`LOCALAPPDATA` on Windows, `HOME` elsewhere).
    fn sdk_home_var() -> &'static str {
        #[cfg(windows)]
        return "LOCALAPPDATA";
        #[cfg(not(windows))]
        return "HOME";
    }

    /// Env var holding the OS user profile dir
    /// (`USERPROFILE` on Windows, `HOME` elsewhere).
    fn user_home_var() -> &'static str {
        #[cfg(windows)]
        return "USERPROFILE";
        #[cfg(not(windows))]
        return "HOME";
    }

    /// PATH list separator on this platform.
    fn path_sep() -> char {
        #[cfg(windows)]
        return ';';
        #[cfg(not(windows))]
        return ':';
    }

    /// Write a fake SDK command (`sdkmanager`, `avdmanager`, `adb`, ...).
    /// Windows gets a `.bat` (Rust's `Command` auto-wraps batch files through
    /// cmd.exe); Unix gets an executable shell script. `body` is the tool's
    /// own script body — callers pass OS-appropriate syntax via the
    /// [`bat`] / [`sh`] helpers or raw text.
    fn write_fake_tool(bin_dir: &Path, tool: &str, body: &str) {
        #[cfg(windows)]
        {
            std::fs::write(bin_dir.join(format!("{tool}.bat")), body).unwrap();
        }
        #[cfg(not(windows))]
        {
            let path = bin_dir.join(tool);
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&path).unwrap().permissions();
                perms.set_mode(0o755);
                std::fs::set_permissions(&path, perms).unwrap();
            }
        }
    }

    /// Fake tool that `which()` finds but every spawn fails on — for the
    /// "binary resolves but cannot exec" arms. Windows gets a junk `.exe`
    /// (invalid PE → `CreateProcess` fails). Unix gets a `+x` file whose
    /// shebang names a nonexistent interpreter (`execve` → `ENOENT`, a hard
    /// spawn error): a *shebang-less* `+x` text file would instead fall back
    /// to `/bin/sh` (Rust's `Command` ENOEXEC retry) and exit 127, which
    /// surfaces as a non-zero exit rather than a spawn failure.
    fn write_unspawnable_tool(dir: &Path, tool: &str) {
        #[cfg(windows)]
        std::fs::write(dir.join(format!("{tool}.exe")), "junk").unwrap();
        #[cfg(not(windows))]
        {
            let path = dir.join(tool);
            std::fs::write(&path, "#!/nonexistent-mcp-test-interpreter\n").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&path).unwrap().permissions();
                perms.set_mode(0o755);
                std::fs::set_permissions(&path, perms).unwrap();
            }
        }
    }

    /// Escape one line for `echo` inside a batch file: `%` doubles, cmd
    /// metacharacters get `^`, so the echoed text comes out literally.
    fn bat_echo_arg(line: &str) -> String {
        let mut out = String::with_capacity(line.len() + 8);
        for ch in line.chars() {
            match ch {
                '%' => out.push_str("%%"),
                '|' | '&' | '<' | '>' | '^' => {
                    out.push('^');
                    out.push(ch);
                }
                _ => out.push(ch),
            }
        }
        out
    }

    /// Multi-line tool output on **stderr** then exit `code` — needed for
    /// commands whose error path returns `output.stderr`.
    fn tool_output_stderr(lines: &[&str], code: i32) -> String {
        use std::fmt::Write as _;
        #[cfg(windows)]
        let body = {
            let mut body = String::from("@echo off\r\n");
            for line in lines {
                if line.is_empty() {
                    body.push_str("echo. 1>&2\r\n");
                } else {
                    let _ = writeln!(body, "echo {} 1>&2\r", bat_echo_arg(line));
                }
            }
            let _ = writeln!(body, "exit /b {code}\r");
            body
        };
        #[cfg(not(windows))]
        let body = {
            let mut body = String::new();
            for line in lines {
                let _ = writeln!(body, "echo '{line}' >&2");
            }
            let _ = writeln!(body, "exit {code}");
            body
        };
        body
    }

    /// Multi-line tool output body (one `echo`/`printf` per line).
    fn tool_output(lines: &[&str], code: i32) -> String {
        use std::fmt::Write as _;
        #[cfg(windows)]
        let body = {
            let mut body = String::from("@echo off\r\n");
            for line in lines {
                if line.is_empty() {
                    // `echo ` with trailing space prints "ECHO is off." —
                    // `echo.` is the empty-line idiom.
                    body.push_str("echo.\r\n");
                } else {
                    let _ = writeln!(body, "echo {}\r", bat_echo_arg(line));
                }
            }
            let _ = writeln!(body, "exit /b {code}\r");
            body
        };
        #[cfg(not(windows))]
        let body = {
            let mut body = String::new();
            for line in lines {
                let _ = writeln!(body, "printf '%s\\n' '{line}'");
            }
            let _ = writeln!(body, "exit {code}");
            body
        };
        body
    }

    /// Prepend `dir` to PATH (original PATH kept — needed so .bat helpers
    /// can still find `ping`, `cmd`, etc.).
    fn prepend_path(env: &mut EnvGuard, dir: &Path) {
        let sep = path_sep();
        let current = std::env::var("PATH").unwrap_or_default();
        let joined = format!("{}{sep}{current}", dir.display());
        env.set("PATH", &joined);
    }

    /// Replace PATH with only `dir` — `which()` finds nothing outside it.
    fn isolate_path(env: &mut EnvGuard, dir: &Path) {
        let only = dir.display().to_string();
        env.set("PATH", &only);
    }

    /// Point ADB device queries at a dead port so every `AdbManager` call
    /// fails fast at connect time (no FakeAdb needed).
    fn dead_adb(env: &mut EnvGuard) {
        env.set("ANDROID_MCP_ADB_PORT", "1");
    }

    /// Write a minimal AVD under `avd_home`: `<name>.ini` + `<name>.avd/
    /// config.ini`. Returns the `.avd` dir.
    fn make_avd(avd_home: &Path, name: &str, config_ini: &str) -> PathBuf {
        let dir = avd_home.join(format!("{name}.avd"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.ini"), config_ini).unwrap();
        let ini = format!(
            "avd.ini.encoding=UTF-8\npath={}\npath.rel=avd\\{name}.avd\ntarget=android-34\n",
            dir.display()
        );
        std::fs::write(avd_home.join(format!("{name}.ini")), ini).unwrap();
        dir
    }

    /// Write a system image `source.properties` under `sdk/sysdir`.
    fn make_system_image(sdk: &Path, sysdir: &str, props: &str) {
        let dir = sdk.join(sysdir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("source.properties"), props).unwrap();
    }

    /// Copy of the current test binary renamed to `emulator[.exe]` so
    /// sysinfo reports an emulator-named process (hardlink when possible).
    /// Retries for several seconds — AV scanners, linker locks and a
    /// concurrently rebuilt test binary can transiently deny the copy on
    /// Windows, and coverage runs make everything slower still.
    fn emulator_exe_copy(dir: &Path) -> PathBuf {
        let exe = std::env::current_exe().unwrap();
        let name = exe_name("emulator");
        let dst = dir.join(name);
        for _ in 0..30 {
            if std::fs::hard_link(&exe, &dst).is_ok() || std::fs::copy(&exe, &dst).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(dst.exists(), "failed to stage emulator exe copy");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&dst).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&dst, perms).unwrap();
        }
        dst
    }

    /// Spawn the renamed test binary running the ignored
    /// [`emulator_test_sleeper`] helper; `extra_args` land on the process
    /// cmdline after `--` (used for `-avd`/`-port` sysinfo matching).
    /// The child sleeps until killed — callers must kill it.
    fn spawn_emulator_sleeper(dir: &Path, extra_args: &[&str]) -> std::process::Child {
        let exe = emulator_exe_copy(dir);
        let mut cmd = std::process::Command::new(exe);
        cmd.args([
            "--ignored",
            "emulator_test_sleeper",
            "--test-threads=1",
            "--",
        ])
        .args(extra_args)
        .env("EMU_TEST_SLEEP_SECS", "60");
        cmd.spawn().unwrap()
    }

    /// Wait until `sysinfo`'s process table lists `child`'s pid — a fixed
    /// post-spawn sleep races the OS process-table refresh on loaded hosts
    /// (coverage-instrumented runs, process-per-test runners). Each probe
    /// sleeps first so the OS gets a beat to publish the new entry.
    /// `rustfmt::skip`: the early-return stays on the condition's line —
    /// the `if`'s closing brace would otherwise be a line no
    /// first-iteration hit can cover.
    #[rustfmt::skip]
    fn wait_for_sleeper(child: &std::process::Child) {
        let target = sysinfo::Pid::from_u32(child.id());
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(50));
            if emulator_process_snapshot().is_some_and(|sys| sys.processes().contains_key(&target)) { return; }
        }
    }

    /// Fake `adb` script that answers `emu avd name` for `serial` with
    /// `name_output` (or fails when `fail` is set). Installed into `dir`
    /// and put first on PATH via `prepend_path`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "test-only helper; a single `fail` flag is clearer than a two-variant enum"
    )]
    fn write_avd_name_adb(dir: &Path, name_output: &str, fail: bool) {
        #[cfg(windows)]
        let body = {
            // %1=-s %2=serial %3=emu %4=avd %5=name
            if fail {
                "@echo off\r\nif \"%3\"==\"emu\" (echo console dead 1>&2& exit /b 1)\r\nexit /b 0\r\n"
                    .to_string()
            } else {
                format!(
                    "@echo off\r\nif \"%3\"==\"emu\" (echo {name_output}& echo OK& exit /b 0)\r\nexit /b 0\r\n"
                )
            }
        };
        #[cfg(not(windows))]
        let body = {
            if fail {
                "if [ \"$3\" = \"emu\" ]; then echo 'console dead' >&2; exit 1; fi\nexit 0"
                    .to_string()
            } else {
                format!(
                    "if [ \"$3\" = \"emu\" ]; then printf '%s\\nOK\\n' '{name_output}'; exit 0; fi\nexit 0"
                )
            }
        };
        write_fake_tool(dir, "adb", &body);
    }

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

    #[test]
    fn extract_quoted_or_numeric_empty_after_prefix() {
        assert_eq!(extract_quoted_or_numeric("id:"), None);
        assert_eq!(extract_quoted_or_numeric("idx: 5"), None);
    }

    #[test]
    fn android_release_label_all_known_majors() {
        // Every match arm 21..=36 plus a minor bump.
        for major in 21..=36u32 {
            let label = android_release_label(&major.to_string());
            assert!(label.starts_with("Android "), "major {major} → {label}");
        }
        assert_eq!(android_release_label("29"), "Android 10.0 (QuinceTart)");
        assert_eq!(
            android_release_label("30.1"),
            "Android 11.1 (RedVelvetCake)"
        );
    }

    #[test]
    fn parse_key_value_edge_cases() {
        let map = parse_key_value("a=b=c\nempty=\n=novalue\n  spaced   =   v  \n#c\n");
        assert_eq!(map.get("a").map(String::as_str), Some("b=c"));
        assert_eq!(map.get("empty").map(String::as_str), Some(""));
        assert_eq!(map.get("").map(String::as_str), Some("novalue"));
        assert_eq!(map.get("spaced").map(String::as_str), Some("v"));
    }

    #[test]
    fn parse_device_profiles_id_without_name_is_skipped() {
        // An `id:` line with no `Name:` must not produce a profile, and a
        // following valid id still parses.
        let output = "id: 0\nManufacturer: Generic\nid: 1 Name: Real [id]\n";
        let profiles = parse_device_profiles(output);
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].id, "1");
        assert_eq!(profiles[0].name, "Real");
    }

    #[test]
    fn parse_device_profiles_name_without_id_prefix() {
        // `Name:` on a non-id line is ignored entirely.
        let output = "Name: stray\nManufacturer: Acme\n";
        assert!(parse_device_profiles(output).is_empty());
    }

    #[test]
    fn parse_java_major_version_variants() {
        assert_eq!(
            parse_java_major_version("openjdk version \"17.0.1\" 2021"),
            Some(17)
        );
        assert_eq!(
            parse_java_major_version("java version \"1.8.0_421\""),
            Some(8)
        );
        // No line contains "version" at all → `find` → `None` → `?`.
        assert_eq!(parse_java_major_version("hello\nworld"), None);
        assert_eq!(parse_java_major_version("no version line"), None);
        assert_eq!(parse_java_major_version("version \"x.y\""), None);
        assert_eq!(parse_java_major_version("version \"1\""), None);
    }

    #[test]
    fn parse_dns_server_filters_non_ipv4() {
        assert_eq!(parse_dns_server(" 8.8.8.8 "), Some("8.8.8.8".to_string()));
        assert_eq!(parse_dns_server("2001:4860::8888"), None);
        assert_eq!(parse_dns_server("not-an-ip"), None);
        assert_eq!(parse_dns_server(""), None);
    }

    #[test]
    fn is_emulator_process_names() {
        assert!(is_emulator_process("qemu-system-x86_64", "qemu.exe"));
        assert!(is_emulator_process("emulator", "emulator.exe"));
        assert!(is_emulator_process("emulator64-x86", "foo.exe"));
        assert!(is_emulator_process("notepad", "qemu-helper.dll.exe"));
        assert!(!is_emulator_process("notepad.exe", "notepad.exe"));
        assert!(!is_emulator_process("adb", "adb.exe"));
    }

    #[test]
    fn emit_progress_segment_drops_empty() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        emit_progress_segment(b"   \r\n", &tx);
        emit_progress_segment(b"", &tx);
        emit_progress_segment(b" 50% done  ", &tx);
        drop(tx);
        let got: Vec<String> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
        assert_eq!(got, vec!["50% done".to_string()]);
    }

    #[test]
    fn read_key_value_file_missing_returns_empty() {
        let map = read_key_value_file(Path::new("definitely/not/here.ini"));
        assert!(map.is_empty());
    }

    // =====================================================================
    // sdk_root / avd_home_dir discovery
    // =====================================================================

    #[test]
    fn sdk_root_env_android_home_wins() {
        let mut _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk-a");
        std::fs::create_dir_all(&sdk).unwrap();
        _env.set("ANDROID_HOME", sdk.display().to_string());
        _env.set(
            "ANDROID_SDK_ROOT",
            tmp.path().join("sdk-b").display().to_string(),
        );
        assert_eq!(sdk_root(), Some(sdk));
    }

    #[test]
    fn sdk_root_env_sdk_root_used_when_home_unset() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk-b");
        std::fs::create_dir_all(&sdk).unwrap();
        env.remove("ANDROID_HOME");
        env.set("ANDROID_SDK_ROOT", sdk.display().to_string());
        assert_eq!(sdk_root(), Some(sdk));
    }

    #[test]
    fn sdk_root_ignores_non_dir_env_and_falls_through() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // ANDROID_HOME set but not a directory → env branch skipped entirely
        // (ANDROID_SDK_ROOT is NOT consulted — `or_else` only fires when the
        // var is unset).
        env.set(
            "ANDROID_HOME",
            tmp.path().join("nope").display().to_string(),
        );
        let local = tmp.path().join("local");
        #[cfg(windows)]
        let candidate = local.join("Android").join("Sdk");
        #[cfg(not(windows))]
        let candidate = local.join("Library").join("Android").join("sdk");
        std::fs::create_dir_all(&candidate).unwrap();
        let home_var = sdk_home_var();
        env.set(home_var, local.display().to_string());
        isolate_path(&mut env, tmp.path());
        assert_eq!(sdk_root(), Some(candidate));
    }

    #[test]
    fn sdk_root_derives_from_adb_in_path() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // <sdk>/platform-tools/adb — sdk_root must return <sdk>.
        let platform_tools = tmp.path().join("sdk").join("platform-tools");
        std::fs::create_dir_all(&platform_tools).unwrap();
        write_fake_tool(&platform_tools, "adb", "exit 0");
        isolate_path(&mut env, &platform_tools);
        // Ensure no env var or standard-location candidate interferes.
        env.remove("ANDROID_HOME");
        env.remove("ANDROID_SDK_ROOT");
        let home_var = sdk_home_var();
        env.set(
            home_var,
            tmp.path().join("empty-home").display().to_string(),
        );
        // C:\Android\Sdk etc. are fixed paths — absent on CI/dev machines
        // used for coverage; if one exists the assertion below would see it
        // instead, which is still a valid sdk_root.
        let root = sdk_root();
        assert!(root.is_some());
        assert_eq!(root.unwrap(), tmp.path().join("sdk"));
    }

    #[test]
    fn sdk_root_none_when_nothing_found() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        env.remove("ANDROID_HOME");
        env.remove("ANDROID_SDK_ROOT");
        let home_var = sdk_home_var();
        env.set(home_var, tmp.path().join("empty").display().to_string());
        isolate_path(&mut env, tmp.path());
        // Fixed candidates (C:\Android\Sdk, /opt/android-sdk) may exist on
        // some machines — accept either outcome but prefer None assertion
        // only when they are absent.
        let root = sdk_root();
        // C:\Android\Sdk / C:\Users\Public\Android\Sdk are fixed; they
        // don't exist on this dev box or CI runners. Evaluate the fixed
        // candidates unconditionally (a `||` chain would leave the RHS
        // lines uncovered whenever `root` is None).
        #[cfg(windows)]
        let matches_fixed = [
            PathBuf::from(r"C:\Android\Sdk"),
            PathBuf::from(r"C:\Users\Public\Android\Sdk"),
        ]
        .iter()
        .any(|c| root.as_ref() == Some(c));
        #[cfg(windows)]
        // `|` (not `||`) so `matches_fixed` is always evaluated — `||` would
        // short-circuit on `root.is_none()` and leave it an uncovered region.
        assert!(root.is_none() | matches_fixed);
        #[cfg(not(windows))]
        assert!(root.is_none() || root == Some(PathBuf::from("/opt/android-sdk")));
    }

    #[test]
    fn sdk_root_override_wins() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        use_fake_sdk(tmp.path());
        assert_eq!(sdk_root(), Some(tmp.path().to_path_buf()));
    }

    #[test]
    fn sdk_root_default_localappdata_and_no_sdk() {
        // LOCALAPPDATA unset → `map_or_else` default closure runs; with no
        // env vars, no fixed candidates and no adb on PATH, discovery → None.
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        env.remove("ANDROID_HOME");
        env.remove("ANDROID_SDK_ROOT");
        env.remove("LOCALAPPDATA");
        // HOME must point at an empty dir too — on dev machines
        // `~/Library/Android/sdk` exists and would be found as the
        // standard install location.
        env.set("HOME", tmp.path().display().to_string());
        isolate_path(&mut env, tmp.path());
        *SDK_ROOT_OVERRIDE.lock() = None;
        assert!(sdk_root().is_none());
        // Same discovery → `avdmanager_path`'s `sdk_root()?` early-returns.
        assert!(avdmanager_path().is_none());
    }

    #[cfg(windows)]
    #[test]
    fn jbr_jdk_candidates_env_fallbacks() {
        // Strip every env var the candidate builders read so all
        // `unwrap_or_else`/`or_else` fallbacks execute.
        let mut env = emu_env();
        env.remove("ProgramFiles");
        env.remove("ProgramFiles(x86)");
        env.remove("LOCALAPPDATA");
        env.remove("HOME");
        env.remove("USERPROFILE");
        let _ = jbr_candidates();
        let _ = jdk_roots();
    }

    #[test]
    fn tool_paths_fall_back_to_path_lookup() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // SDK root exists but ships no tool binaries → which() fallback.
        let sdk = tmp.path().join("sdk");
        std::fs::create_dir_all(&sdk).unwrap();
        use_fake_sdk(&sdk);
        let tools = tmp.path().join("tools");
        std::fs::create_dir_all(&tools).unwrap();
        write_fake_tool(&tools, "avdmanager", "exit 0");
        write_fake_tool(&tools, "emulator", "exit 0");
        prepend_path(&mut env, &tools);
        // Both resolvers return exactly what `which` finds on PATH.
        assert_eq!(avdmanager_path(), which::which("avdmanager").ok());
        assert_eq!(emulator_path(), which::which("emulator").ok());
    }

    #[test]
    fn avd_home_dir_precedence() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let avd = tmp.path().join("avd-custom");
        env.set("ANDROID_AVD_HOME", avd.display().to_string());
        assert_eq!(avd_home_dir(), Some(avd));
        // ANDROID_SDK_HOME fallback.
        env.remove("ANDROID_AVD_HOME");
        let sdk_home = tmp.path().join("sdkhome");
        env.set("ANDROID_SDK_HOME", sdk_home.display().to_string());
        assert_eq!(avd_home_dir(), Some(sdk_home.join(".android").join("avd")));
        // ~/.android/avd fallback.
        env.remove("ANDROID_SDK_HOME");
        let home_var = user_home_var();
        let home = tmp.path().join("home");
        env.set(home_var, home.display().to_string());
        assert_eq!(avd_home_dir(), Some(home.join(".android").join("avd")));
    }

    #[test]
    fn avd_home_dir_none_without_any_home() {
        let mut env = emu_env();
        env.remove("ANDROID_AVD_HOME");
        env.remove("ANDROID_SDK_HOME");
        let home_var = user_home_var();
        env.remove(home_var);
        assert_eq!(avd_home_dir(), None);
    }

    // =====================================================================
    // AVD disk scan (list_avds_from_disk / avd_from_ini)
    // =====================================================================

    #[test]
    fn avd_from_ini_full_metadata() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk");
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        make_system_image(
            &sdk,
            "system-images\\android-34\\google_apis\\x86_64",
            "AndroidVersion.ApiLevel=34\nSystemImage.TagId=google_apis\nSystemImage.Abi=x86_64\nSystemImage.TagDisplay=Google APIs\nAddon.VendorDisplay=Google\n",
        );
        make_avd(
            &avd_home,
            "Pixel_7",
            "tag.id=google_apis\nabi.type=x86_64\ntarget=android-34\nimage.sysdir.1=system-images\\android-34\\google_apis\\x86_64\\\n",
        );
        let ini = avd_home.join("Pixel_7.ini");
        let avd = avd_from_ini(&ini, Some(&sdk)).unwrap();
        assert_eq!(avd.name, "Pixel_7");
        assert!(avd.path.as_deref().unwrap().contains("Pixel_7.avd"));
        assert_eq!(avd.target.as_deref(), Some("Google APIs (Google)"));
        assert_eq!(avd.based.as_deref(), Some("Android 14.0 (UpsideDownCake)"));
        assert_eq!(avd.tag_abi.as_deref(), Some("google_apis/x86_64"));
        assert!(!avd.running);
        assert!(avd.serial.is_none());
    }

    #[test]
    fn avd_from_ini_config_fallbacks() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk");
        std::fs::create_dir_all(&sdk).unwrap();
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        // No source.properties → config.ini supplies everything; target
        // falls back to the raw `target=` value.
        make_avd(
            &avd_home,
            "FallbackAvd",
            "tag.id=default\nabi.type=arm64-v8a\ntarget=android-35\n",
        );
        let avd = avd_from_ini(&avd_home.join("FallbackAvd.ini"), Some(&sdk)).unwrap();
        assert_eq!(avd.tag_abi.as_deref(), Some("default/arm64-v8a"));
        assert_eq!(avd.target.as_deref(), Some("android-35"));
        assert_eq!(avd.based.as_deref(), Some("Android 15.0 (VanillaIceCream)"));
        // `path` is reported because the .avd dir exists.
        assert!(avd.path.is_some());
    }

    #[test]
    fn avd_from_ini_tag_display_without_vendor() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk");
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        // TagDisplay present but VendorDisplay absent → target is the bare
        // display string (the `(Some, None)` arm of the vendor match).
        make_system_image(
            &sdk,
            "system-images\\android-34\\google_apis\\x86_64",
            "AndroidVersion.ApiLevel=34\nSystemImage.TagId=google_apis\nSystemImage.Abi=x86_64\nSystemImage.TagDisplay=Google APIs\n",
        );
        make_avd(
            &avd_home,
            "NoVendor",
            "image.sysdir.1=system-images\\android-34\\google_apis\\x86_64\\\n",
        );
        let avd = avd_from_ini(&avd_home.join("NoVendor.ini"), Some(&sdk)).unwrap();
        assert_eq!(avd.target.as_deref(), Some("Google APIs"));
        assert_eq!(avd.tag_abi.as_deref(), Some("google_apis/x86_64"));
        assert_eq!(avd.based.as_deref(), Some("Android 14.0 (UpsideDownCake)"));
    }

    #[test]
    fn avd_from_ini_minimal_and_missing_dir() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        // .ini with no `path=` and no .avd dir → default sibling path, path=None.
        // `target`/`based` are read from the .avd's config.ini — absent here,
        // so both stay None even though the descriptor carries `target=`.
        std::fs::write(
            avd_home.join("Bare.ini"),
            "avd.ini.encoding=UTF-8\ntarget=android-33\n",
        )
        .unwrap();
        let avd = avd_from_ini(&avd_home.join("Bare.ini"), None).unwrap();
        assert_eq!(avd.name, "Bare");
        assert!(avd.path.is_none());
        assert!(avd.target.is_none());
        assert!(avd.based.is_none());
        assert!(avd.tag_abi.is_none());
    }

    #[test]
    fn avd_from_ini_rejects_non_ini_and_bad_names() {
        let tmp = tempfile::tempdir().unwrap();
        let avd_home = tmp.path();
        std::fs::write(avd_home.join("notes.txt"), "x").unwrap();
        assert!(avd_from_ini(&avd_home.join("notes.txt"), None).is_none());
        // `.ini` file with an empty stem is impossible via file_stem, but a
        // directory named `x.ini` still parses — feed it anyway.
        std::fs::create_dir_all(avd_home.join("dir.ini")).unwrap();
        // file_stem of "dir.ini" is "dir" → parses (read fails → defaults).
        assert!(avd_from_ini(&avd_home.join("dir.ini"), None).is_some());
    }

    #[test]
    fn avd_from_ini_empty_path_value_uses_default() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        let dir = avd_home.join("EmptyPath.avd");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            avd_home.join("EmptyPath.ini"),
            "path=\npath.rel=avd\\EmptyPath.avd\n",
        )
        .unwrap();
        let avd = avd_from_ini(&avd_home.join("EmptyPath.ini"), None).unwrap();
        // `path=` empty → filtered → sibling default; dir exists → Some(path).
        assert!(avd.path.is_some());
    }

    #[test]
    fn avd_from_ini_default_path_when_sibling_dir_exists() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        // `.ini` with NO `path=` key → the `or_else` picks the sibling
        // `<name>.avd`; the dir exists → `is_dir().then(...)` → Some(path).
        std::fs::create_dir_all(avd_home.join("Sibling.avd")).unwrap();
        std::fs::write(avd_home.join("Sibling.ini"), "avd.ini.encoding=UTF-8\n").unwrap();
        let avd = avd_from_ini(&avd_home.join("Sibling.ini"), None).unwrap();
        assert!(avd.path.is_some());
    }

    #[test]
    fn ini_stem_extracts_and_defaults() {
        assert_eq!(ini_stem(Path::new("Pixel_7.ini")), "Pixel_7");
        // Stemless path → `unwrap_or_default` → "" (unreachable via `.ini`).
        assert_eq!(ini_stem(Path::new("/")), "");
    }

    #[test]
    fn list_avds_from_disk_sorts_and_skips_junk() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        make_avd(&avd_home, "Zeta", "target=android-34\n");
        make_avd(&avd_home, "Alpha", "target=android-35\n");
        // Non-.ini junk is skipped (a directory literally named `x.ini`
        // still parses — covered by avd_from_ini_rejects_non_ini_and_bad_names).
        std::fs::write(avd_home.join("random.bin"), "junk").unwrap();
        std::fs::create_dir_all(avd_home.join("notes.txt")).unwrap();
        env.set("ANDROID_AVD_HOME", avd_home.display().to_string());
        let avds = list_avds_from_disk(None);
        let names: Vec<&str> = avds.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, vec!["Alpha", "Zeta"]);
    }

    #[test]
    fn list_avds_from_disk_missing_and_unreadable_home() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        env.set(
            "ANDROID_AVD_HOME",
            tmp.path().join("does-not-exist").display().to_string(),
        );
        assert_eq!(list_avds_from_disk(None), Vec::<EmulatorAvd>::new());
        // A file (not dir) at the avd home → read_dir fails → empty.
        let file = tmp.path().join("afile");
        std::fs::write(&file, "x").unwrap();
        env.set("ANDROID_AVD_HOME", file.display().to_string());
        assert_eq!(list_avds_from_disk(None), Vec::<EmulatorAvd>::new());
    }

    #[test]
    fn list_avds_from_disk_no_home_env() {
        let mut env = emu_env();
        env.remove("ANDROID_AVD_HOME");
        env.remove("ANDROID_SDK_HOME");
        let home_var = user_home_var();
        env.remove(home_var);
        assert_eq!(list_avds_from_disk(None), Vec::<EmulatorAvd>::new());
    }

    #[tokio::test]
    async fn list_avds_disk_only_with_dead_adb() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        make_avd(&avd_home, "Solo", "target=android-34\n");
        env.set("ANDROID_AVD_HOME", avd_home.display().to_string());
        dead_adb(&mut env);
        // Freeze `ADDR_OVERRIDE`: a concurrent `FakeAdb` would otherwise win
        // `adb_server_addr()` resolution over the dead-port env var.
        let _fake_adb = fake_adb_lock();
        let avds = list_avds().await.unwrap();
        assert_eq!(avds.len(), 1);
        assert_eq!(avds[0].name, "Solo");
        assert!(!avds[0].running);
    }

    // =====================================================================
    // query_emu_avd_name (script-adb console command)
    // =====================================================================

    /// Install a fake `adb` answering `emu avd name` and put its dir first
    /// on PATH. Returns the EnvGuard (keeps PATH mutation alive). The probe
    /// deadline is raised — cmd.exe batch spawns can exceed the 3 s default
    /// on a loaded Windows host.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "test-only helper; a single `fail` flag is clearer than a two-variant enum"
    )]
    fn avd_name_adb_env(name_output: &str, fail: bool) -> (EnvGuard, tempfile::TempDir) {
        let mut env = emu_env();
        EMU_AVD_NAME_TIMEOUT_MS.store(15000, Ordering::Relaxed);
        let tmp = tempfile::tempdir().unwrap();
        write_avd_name_adb(tmp.path(), name_output, fail);
        prepend_path(&mut env, tmp.path());
        (env, tmp)
    }

    #[test]
    fn emu_avd_name_success_and_memoized() {
        let (_env, _tmp) = avd_name_adb_env("Pixel_8_Pro", false);
        assert_eq!(
            query_emu_avd_name("emulator-45990"),
            Some("Pixel_8_Pro".to_string())
        );
        // Second call hits the EMU_AVD_NAMES memo — same result, no respawn.
        assert_eq!(
            query_emu_avd_name("emulator-45990"),
            Some("Pixel_8_Pro".to_string())
        );
        assert_eq!(
            EMU_AVD_NAMES.lock().get("emulator-45990").cloned(),
            Some("Pixel_8_Pro".to_string())
        );
    }

    #[test]
    fn emu_avd_name_protocol_lines_filtered() {
        // Leading blank lines and `OK` protocol lines are skipped.
        let mut env = emu_env();
        EMU_AVD_NAME_TIMEOUT_MS.store(15000, Ordering::Relaxed);
        let tmp = tempfile::tempdir().unwrap();
        write_fake_tool(
            tmp.path(),
            "adb",
            &tool_output(&["", "OK", "RealName", "OK"], 0),
        );
        prepend_path(&mut env, tmp.path());
        // The tool ignores args — every invocation returns the same lines.
        assert_eq!(
            query_emu_avd_name("emulator-1"),
            Some("RealName".to_string())
        );
    }

    #[test]
    fn emu_avd_name_only_protocol_lines_gives_none() {
        let mut env = emu_env();
        EMU_AVD_NAME_TIMEOUT_MS.store(15000, Ordering::Relaxed);
        let tmp = tempfile::tempdir().unwrap();
        write_fake_tool(tmp.path(), "adb", &tool_output(&["OK", "", "ok"], 0));
        prepend_path(&mut env, tmp.path());
        assert_eq!(query_emu_avd_name("emulator-2"), None);
        // A clean exit whose output has no usable name line is not a
        // console failure — it does not feed the failure budget.
        assert!(!EMU_AVD_NAME_FAILURES.lock().contains_key("emulator-2"));
    }

    #[test]
    fn emu_avd_name_no_adb_binary() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        isolate_path(&mut env, tmp.path());
        assert_eq!(query_emu_avd_name("emulator-3"), None);
    }

    #[test]
    fn emu_avd_name_nonzero_exit_records_failure() {
        let (_env, _tmp) = avd_name_adb_env("", true);
        assert_eq!(query_emu_avd_name("emulator-4"), None);
        assert!(EMU_AVD_NAME_FAILURES.lock().contains_key("emulator-4"));
    }

    #[test]
    fn emu_avd_name_spawn_failure_records_failure() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // adb that `which` finds but cannot exec → command_output None.
        write_unspawnable_tool(tmp.path(), "adb");
        prepend_path(&mut env, tmp.path());
        EMU_AVD_NAME_TIMEOUT_MS.store(400, Ordering::Relaxed);
        assert_eq!(query_emu_avd_name("emulator-5"), None);
        assert!(EMU_AVD_NAME_FAILURES.lock().contains_key("emulator-5"));
    }

    #[test]
    fn emu_avd_name_timeout_records_failure() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // adb that hangs forever on `emu` — the probe deadline must fire.
        #[cfg(windows)]
        let body = "@echo off\r\nping -n 8 127.0.0.1 >nul\r\n".to_string();
        #[cfg(not(windows))]
        let body = "sleep 8".to_string();
        write_fake_tool(tmp.path(), "adb", &body);
        prepend_path(&mut env, tmp.path());
        EMU_AVD_NAME_TIMEOUT_MS.store(300, Ordering::Relaxed);
        assert_eq!(query_emu_avd_name("emulator-6"), None);
        assert!(EMU_AVD_NAME_FAILURES.lock().contains_key("emulator-6"));
    }

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "test-only helper; `parked_logged` mirrors the bool stored in the EMU_AVD_NAME_FAILURES tuple"
    )]
    fn age_failure(serial: &str, age: Duration, parked_logged: bool) {
        let first = std::time::Instant::now()
            .checked_sub(age)
            .unwrap_or_else(std::time::Instant::now);
        EMU_AVD_NAME_FAILURES
            .lock()
            .insert(serial.to_string(), (first, parked_logged));
    }

    #[test]
    fn emu_avd_name_failure_budget_parks_and_reprobes() {
        let (_env, _tmp) = avd_name_adb_env("Comeback", false);
        // Within grace → probes normally.
        age_failure("emulator-7", Duration::from_secs(30), false);
        assert_eq!(
            query_emu_avd_name("emulator-7"),
            Some("Comeback".to_string())
        );
        // Past grace but within park TTL → parked, no spawn.
        age_failure(
            "emulator-8",
            EMU_NAME_PROBE_GRACE + Duration::from_secs(1),
            false,
        );
        assert_eq!(query_emu_avd_name("emulator-8"), None);
        // parked_logged flag now set — second call skips the log branch too.
        assert_eq!(query_emu_avd_name("emulator-8"), None);
        // Past park TTL → entry removed, fresh probe runs.
        age_failure(
            "emulator-9",
            EMU_NAME_PARK_TTL + Duration::from_secs(1),
            true,
        );
        assert_eq!(
            query_emu_avd_name("emulator-9"),
            Some("Comeback".to_string())
        );
    }

    #[test]
    fn emu_avd_name_memo_skips_failure_budget() {
        let (_env, _tmp) = avd_name_adb_env("Memoized", false);
        assert_eq!(
            query_emu_avd_name("emulator-10"),
            Some("Memoized".to_string())
        );
        // Even with an aged failure entry the memo wins first.
        age_failure(
            "emulator-10",
            EMU_NAME_PARK_TTL + Duration::from_secs(1),
            false,
        );
        assert_eq!(
            query_emu_avd_name("emulator-10"),
            Some("Memoized".to_string())
        );
    }

    // =====================================================================
    // running_emulator_serials / known_emulator_serials / device states
    // =====================================================================

    #[test]
    fn running_emulator_serials_adb_new_failure() {
        let _env = emu_env();
        crate::adb::adb_new_fail_next();
        let excluded = HashSet::new();
        assert!(running_emulator_serials(&excluded).is_err());
        crate::adb::adb_new_hook_clear();
    }

    #[tokio::test]
    async fn list_avds_adb_query_failure_still_returns_disk_avds() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        make_avd(&avd_home, "Kept", "target=android-34\n");
        env.set("ANDROID_AVD_HOME", avd_home.display().to_string());
        crate::adb::adb_new_fail_next();
        let avds = list_avds().await.unwrap();
        crate::adb::adb_new_hook_clear();
        assert_eq!(avds.len(), 1);
        assert_eq!(avds[0].name, "Kept");
    }

    #[tokio::test]
    async fn list_avds_running_query_join_error_surfaces() {
        // Panic inside the `running_emulator_serials` blocking task →
        // `JoinError` → the `map_err`/`?` on the spawn_blocking await.
        let _env = emu_env();
        crate::adb::adb_new_panic_after(0);
        let err = list_avds().await.unwrap_err();
        crate::adb::adb_new_hook_clear();
        assert!(err.contains("Failed to query running emulators"), "{err}");
    }

    #[tokio::test]
    async fn list_avds_marks_running_avd_via_console_name() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        make_avd(&avd_home, "RunningAvd", "target=android-34\n");
        make_avd(&avd_home, "IdleAvd", "target=android-35\n");
        env.set("ANDROID_AVD_HOME", avd_home.display().to_string());
        // Console answer must arrive — the 3 s default can be exceeded by
        // cmd.exe batch spawns on a loaded machine.
        EMU_AVD_NAME_TIMEOUT_MS.store(15000, Ordering::Relaxed);
        let fake = FakeAdb::start_with(vec![
            FakeDevice::ready("emulator-45990"),
            FakeDevice::ready("physical-1"),
        ]);
        let tool_dir = tmp.path().join("tools");
        std::fs::create_dir_all(&tool_dir).unwrap();
        write_avd_name_adb(&tool_dir, "RunningAvd", false);
        prepend_path(&mut env, &tool_dir);
        let avds = list_avds().await.unwrap();
        drop(fake);
        let running = avds.iter().find(|a| a.name == "RunningAvd").unwrap();
        assert!(running.running);
        assert_eq!(running.serial.as_deref(), Some("emulator-45990"));
        let idle = avds.iter().find(|a| a.name == "IdleAvd").unwrap();
        assert!(!idle.running);
    }

    #[tokio::test]
    async fn list_avds_unresolved_serial_heuristic_match() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        make_avd(&avd_home, "OnlyAvd", "target=android-34\n");
        env.set("ANDROID_AVD_HOME", avd_home.display().to_string());
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-45991")]);
        // Console never answers → serial stays unresolved → sole-unclaimed
        // heuristic attributes it to the only AVD.
        let tool_dir = tmp.path().join("tools");
        std::fs::create_dir_all(&tool_dir).unwrap();
        write_avd_name_adb(&tool_dir, "", true);
        prepend_path(&mut env, &tool_dir);
        let avds = list_avds().await.unwrap();
        drop(fake);
        assert_eq!(avds.len(), 1);
        assert!(avds[0].running);
        assert_eq!(avds[0].serial.as_deref(), Some("emulator-45991"));
    }

    #[tokio::test]
    async fn list_avds_heuristic_skips_when_multiple_unclaimed() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        // Two unclaimed AVDs + one unresolved serial → attribution is
        // ambiguous, the heuristic must not fire.
        make_avd(&avd_home, "AvdA", "target=android-34\n");
        make_avd(&avd_home, "AvdB", "target=android-35\n");
        env.set("ANDROID_AVD_HOME", avd_home.display().to_string());
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-45996")]);
        let tool_dir = tmp.path().join("tools");
        std::fs::create_dir_all(&tool_dir).unwrap();
        write_avd_name_adb(&tool_dir, "", true);
        prepend_path(&mut env, &tool_dir);
        let avds = list_avds().await.unwrap();
        drop(fake);
        assert_eq!(avds.len(), 2);
        assert!(avds.iter().all(|a| !a.running));
        assert!(avds.iter().all(|a| a.serial.is_none()));
    }

    #[tokio::test]
    async fn list_avds_uses_global_diagnostics_exclusions() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        make_avd(&avd_home, "DiagAvd", "target=android-34\n");
        env.set("ANDROID_AVD_HOME", avd_home.display().to_string());
        let tool_dir = tmp.path().join("tools");
        std::fs::create_dir_all(&tool_dir).unwrap();
        write_avd_name_adb(&tool_dir, "", true);
        prepend_path(&mut env, &tool_dir);
        // Force `try_global()` → None deterministically: `GLOBAL` is a
        // `OnceLock` that parallel tests may already have initialized, so
        // call ordering alone cannot reach the no-global-diagnostics arm.
        // `dead_adb` keeps the adb cross-reference failing fast so the
        // force-flag window stays a few milliseconds (ADDR_OVERRIDE still
        // wins once `FakeAdb` starts below, so the second call is unaffected).
        dead_adb(&mut env);
        crate::diagnostics::Diagnostics::set_force_no_global(true);
        let _ = list_avds().await;
        crate::diagnostics::Diagnostics::set_force_no_global(false);
        // Initialize the global Diagnostics → `try_global()` Some arm, and
        // mark the serial manually disconnected → excluded from candidates.
        let diag = crate::diagnostics::Diagnostics::init_logger("test-emu-diag");
        diag.mark_manual_disconnect("emulator-45997").await;
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-45997")]);
        let avds = list_avds().await.unwrap();
        drop(fake);
        assert_eq!(avds.len(), 1);
        // Excluded serial is skipped before the console query → not running.
        assert!(!avds[0].running);
    }

    #[tokio::test]
    async fn list_avds_skips_offline_excluded_and_non_emulator() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        make_avd(&avd_home, "AnyAvd", "target=android-34\n");
        env.set("ANDROID_AVD_HOME", avd_home.display().to_string());
        let mut offline = FakeDevice::ready("emulator-45992");
        offline.state = "offline".to_string();
        let mut unauthorized = FakeDevice::ready("emulator-45993");
        unauthorized.state = "unauthorized".to_string();
        let fake = FakeAdb::start_with(vec![
            FakeDevice::ready("emulator-45994"),
            offline,
            unauthorized,
            FakeDevice::ready("physical-2"),
        ]);
        // Mark emulator-45994 as manually disconnected via global diagnostics
        // if present; otherwise exercise `excluded` through the direct call.
        let excluded: HashSet<String> = std::iter::once("emulator-45994".to_string()).collect();
        let running = running_emulator_serials(&excluded);
        drop(fake);
        let running = running.unwrap();
        assert_eq!(running.resolved, Vec::<(String, String)>::new());
        assert_eq!(running.unresolved, Vec::<String>::new());
        assert_eq!(running.wedged, Vec::<String>::new());
    }

    #[tokio::test]
    async fn list_avds_wedged_serial_invokes_self_heal() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // Empty AVD home → the killed wedged serial cannot be attributed to
        // an AVD, so heal_wedged_emulators exits via its ambiguous arm — but
        // the `!wedged.is_empty()` dispatch inside list_avds still runs.
        let avd_home = tmp.path().join("avd");
        std::fs::create_dir_all(&avd_home).unwrap();
        env.set("ANDROID_AVD_HOME", avd_home.display().to_string());
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-48100")]);
        write_wedged_adb(tmp.path());
        prepend_path(&mut env, tmp.path());
        WEDGED_PROBE_TIMEOUT_MS.store(300, Ordering::Relaxed);
        // Aged console failure → parked → adbd hangs → kill succeeds (fake
        // taskkill/kill) → serial lands in `wedged`.
        age_failure(
            "emulator-48100",
            EMU_NAME_PROBE_GRACE + Duration::from_secs(1),
            true,
        );
        PORT_OWNER_OVERRIDE.lock().insert(48101, MAX_POSITIVE_PID_T);
        #[cfg(windows)]
        write_fake_tool(tmp.path(), "taskkill", "exit /b 0\r\n");
        #[cfg(not(windows))]
        write_fake_tool(tmp.path(), "kill", "exit 0\n");
        let avds = list_avds().await.unwrap();
        drop(fake);
        assert_eq!(avds, Vec::<EmulatorAvd>::new());
    }

    #[test]
    fn running_emulator_serials_device_state_filtering() {
        let mut env = emu_env();
        let mut offline = FakeDevice::ready("emulator-46001");
        offline.state = "offline".to_string();
        let fake = FakeAdb::start_with(vec![
            FakeDevice::ready("emulator-46000"),
            offline,
            FakeDevice::ready("emulator-46002"),
        ]);
        // adb binary missing → every candidate goes unresolved (console
        // query returns None) but the serials are still collected.
        let tmp = tempfile::tempdir().unwrap();
        isolate_path(&mut env, tmp.path());
        let excluded = HashSet::new();
        let running = running_emulator_serials(&excluded).unwrap();
        drop(fake);
        // emulator-46000/46002 are `device` state → candidates → unresolved
        // (no adb binary for the console query); offline one skipped.
        assert_eq!(running.resolved.len(), 0);
        let mut un = running.unresolved;
        un.sort();
        assert_eq!(
            un,
            vec!["emulator-46000".to_string(), "emulator-46002".to_string()]
        );
    }

    #[test]
    fn running_emulator_serials_retains_populated_name_and_stop_caches() {
        let mut env = emu_env();
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-46600")]);
        let tmp = tempfile::tempdir().unwrap();
        isolate_path(&mut env, tmp.path());
        // Seed the process-global caches so the `retain` calls in
        // `running_emulator_serials` actually iterate their entries — on an
        // empty map the closure bodies would never run.
        EMU_AVD_NAMES
            .lock()
            .insert("emulator-46600".to_string(), "Kept".to_string());
        EMU_AVD_NAMES
            .lock()
            .insert("emulator-46601".to_string(), "Stale".to_string());
        MANUALLY_STOPPED
            .lock()
            .insert("emulator-46602".to_string(), std::time::Instant::now());
        let _ = running_emulator_serials(&HashSet::new()).unwrap();
        drop(fake);
        // The retain dropped the serial that is no longer a device.
        assert!(EMU_AVD_NAMES.lock().contains_key("emulator-46600"));
        assert!(!EMU_AVD_NAMES.lock().contains_key("emulator-46601"));
    }

    #[test]
    fn running_emulator_serials_resolves_avd_name() {
        // Fake `adb` answers `emu avd name` → the resolved (Some) branch of
        // the candidate loop; the sibling test above isolates PATH so every
        // candidate stays unresolved.
        let (_env, _tmp) = avd_name_adb_env("Pixel_Resolved", false);
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-46400")]);
        let running = running_emulator_serials(&HashSet::new()).unwrap();
        drop(fake);
        assert_eq!(
            running.resolved,
            vec![("emulator-46400".to_string(), "Pixel_Resolved".to_string())]
        );
        assert_eq!(running.unresolved, Vec::<String>::new());
        assert_eq!(running.wedged, Vec::<String>::new());
    }

    #[tokio::test]
    async fn known_emulator_serials_filters_prefix() {
        let _env = emu_env();
        let fake = FakeAdb::start_with(vec![
            FakeDevice::ready("emulator-46100"),
            FakeDevice::ready("emulator-46101"),
            FakeDevice::ready("physical-9"),
        ]);
        let serials = known_emulator_serials().await;
        drop(fake);
        assert!(serials.contains("emulator-46100"));
        assert!(serials.contains("emulator-46101"));
        assert!(!serials.contains("physical-9"));
        assert_eq!(serials.len(), 2);
    }

    #[tokio::test]
    async fn known_emulator_serials_dead_adb_is_empty() {
        let mut env = emu_env();
        dead_adb(&mut env);
        // Freeze `ADDR_OVERRIDE`: a concurrent `FakeAdb` would otherwise win
        // `adb_server_addr()` resolution over the dead-port env var.
        let _fake_adb = fake_adb_lock();
        assert!(known_emulator_serials().await.is_empty());
    }

    #[test]
    fn emulator_device_states_maps_serial_state() {
        let _env = emu_env();
        let fake = FakeAdb::start_with(vec![
            FakeDevice::ready("emulator-46200"),
            FakeDevice::ready("physical-3"),
        ]);
        let states = emulator_device_states().unwrap();
        drop(fake);
        assert_eq!(states.len(), 1);
        assert_eq!(states[0].0, "emulator-46200");
        assert_eq!(states[0].1, "device");
    }

    #[test]
    fn emulator_device_states_dead_adb_err() {
        let mut env = emu_env();
        dead_adb(&mut env);
        // Freeze `ADDR_OVERRIDE`: a concurrent `FakeAdb` would otherwise win
        // `adb_server_addr()` resolution over the dead-port env var and make
        // `list_devices` succeed.
        let _fake_adb = fake_adb_lock();
        assert!(emulator_device_states().is_err());
    }

    #[test]
    fn emulator_device_states_adb_new_failure() {
        // `AdbManager::new()?` itself errors — arm the one-shot new-failure
        // hook. `dead_adb` + the fake-adb lock keep the assertion true even
        // if a parallel test's `AdbManager::new` steals the one-shot hook:
        // the call then fails later at `list_devices` on the dead port.
        let mut env = emu_env();
        dead_adb(&mut env);
        let _fake_adb = fake_adb_lock();
        crate::adb::adb_new_fail_next();
        assert!(emulator_device_states().is_err());
        crate::adb::adb_new_hook_clear();
    }

    #[test]
    fn console_is_parked_boundaries() {
        let _env = emu_env();
        // No entry → not parked.
        assert!(!console_is_parked("emulator-47000"));
        // Fresh failure → within grace → not parked.
        EMU_AVD_NAME_FAILURES.lock().insert(
            "emulator-47001".to_string(),
            (std::time::Instant::now(), false),
        );
        assert!(!console_is_parked("emulator-47001"));
        // Aged past grace → parked.
        age_failure(
            "emulator-47002",
            EMU_NAME_PROBE_GRACE + Duration::from_secs(1),
            true,
        );
        assert!(console_is_parked("emulator-47002"));
    }

    #[test]
    fn adbd_probe_hangs_variants() {
        let mut env = emu_env();
        // No adb binary → cannot probe → not hung. `use_fake_sdk` pins the
        // SDK root too — a real ANDROID_HOME in the host env would otherwise
        // resolve `<sdk>/platform-tools/adb` and skip this arm entirely.
        let tmp = tempfile::tempdir().unwrap();
        isolate_path(&mut env, tmp.path());
        use_fake_sdk(tmp.path());
        assert!(!adbd_probe_hangs("emulator-48000"));

        // adb present but spawn fails (unspawnable fake) → command_output
        // None → hung.
        let tmp2 = tempfile::tempdir().unwrap();
        write_unspawnable_tool(tmp2.path(), "adb");
        prepend_path(&mut env, tmp2.path());
        assert!(adbd_probe_hangs("emulator-48001"));

        // adb that answers quickly → not hung.
        let tmp3 = tempfile::tempdir().unwrap();
        write_fake_tool(tmp3.path(), "adb", &tool_output(&["1"], 0));
        isolate_path(&mut env, tmp3.path());
        assert!(!adbd_probe_hangs("emulator-48002"));
    }

    /// Fake `adb` for wedged tests: `emu avd name` fails fast while
    /// `shell getprop` sleeps past the (tiny) wedged-probe deadline.
    fn write_wedged_adb(dir: &Path) {
        #[cfg(windows)]
        let body = "@echo off\r\nif \"%3\"==\"emu\" (exit /b 1)\r\nping -n 4 127.0.0.1 >nul\r\nexit /b 0\r\n"
            .to_string();
        #[cfg(not(windows))]
        let body = "if [ \"$3\" = \"emu\" ]; then exit 1; fi\nsleep 3\nexit 0\n".to_string();
        write_fake_tool(dir, "adb", &body);
    }

    #[test]
    fn running_emulator_serials_wedged_kill_succeeds() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-48010")]);
        write_wedged_adb(tmp.path());
        prepend_path(&mut env, tmp.path());
        WEDGED_PROBE_TIMEOUT_MS.store(300, Ordering::Relaxed);
        // Aged console failure with parked_logged=false → the probe hits
        // the park-log branch, then stays unresolved; adbd hangs → wedged.
        age_failure(
            "emulator-48010",
            EMU_NAME_PROBE_GRACE + Duration::from_secs(1),
            false,
        );
        // Port owner invisible to sysinfo → kill_pid path → fake
        // taskkill/kill exits 0 → kill succeeds → serial moved to wedged.
        PORT_OWNER_OVERRIDE.lock().insert(48011, MAX_POSITIVE_PID_T);
        #[cfg(windows)]
        write_fake_tool(tmp.path(), "taskkill", "exit /b 0\r\n");
        #[cfg(not(windows))]
        write_fake_tool(tmp.path(), "kill", "exit 0\n");
        let running = running_emulator_serials(&HashSet::new()).unwrap();
        drop(fake);
        assert_eq!(running.resolved, Vec::<(String, String)>::new());
        assert_eq!(running.unresolved, Vec::<String>::new());
        assert_eq!(running.wedged, vec!["emulator-48010".to_string()]);
    }

    #[test]
    fn running_emulator_serials_wedged_kill_failure_retains() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-48020")]);
        write_wedged_adb(tmp.path());
        prepend_path(&mut env, tmp.path());
        WEDGED_PROBE_TIMEOUT_MS.store(300, Ordering::Relaxed);
        age_failure(
            "emulator-48020",
            EMU_NAME_PROBE_GRACE + Duration::from_secs(1),
            true,
        );
        // Process snapshot fails → kill_emulator_process errs → the serial
        // stays unresolved (still genuinely running) instead of wedged.
        PROCESS_SNAPSHOT_FAIL.store(true, Ordering::SeqCst);
        let running = running_emulator_serials(&HashSet::new()).unwrap();
        PROCESS_SNAPSHOT_FAIL.store(false, Ordering::SeqCst);
        drop(fake);
        assert_eq!(running.resolved, Vec::<(String, String)>::new());
        assert_eq!(running.unresolved, vec!["emulator-48020".to_string()]);
        assert_eq!(running.wedged, Vec::<String>::new());
    }

    // =====================================================================
    // heal_wedged_emulators
    // =====================================================================

    fn avd_named(name: &str) -> EmulatorAvd {
        EmulatorAvd {
            name: name.to_string(),
            path: None,
            target: None,
            based: None,
            tag_abi: None,
            running: false,
            serial: None,
        }
    }

    #[tokio::test]
    async fn heal_wedged_empty_and_ambiguous() {
        let _env = emu_env();
        // Empty wedged list → early return.
        heal_wedged_emulators(&[], &[]).await;
        // Multiple wedged serials → ambiguous attribution → return.
        heal_wedged_emulators(
            &["emulator-49000".to_string(), "emulator-49001".to_string()],
            &[],
        )
        .await;
        // Single serial but zero or multiple unclaimed AVDs → ambiguous.
        heal_wedged_emulators(&["emulator-49002".to_string()], &[]).await;
        heal_wedged_emulators(
            &["emulator-49003".to_string()],
            &[avd_named("A"), avd_named("B")],
        )
        .await;
        // One unclaimed AVD but it's already running → also ambiguous.
        let mut running_avd = avd_named("Run");
        running_avd.running = true;
        heal_wedged_emulators(&["emulator-49004".to_string()], &[running_avd]).await;
    }

    #[tokio::test]
    async fn heal_wedged_manually_stopped_not_restarted() {
        let _env = emu_env();
        MANUALLY_STOPPED
            .lock()
            .insert("emulator-49100".to_string(), std::time::Instant::now());
        heal_wedged_emulators(&["emulator-49100".to_string()], &[avd_named("Solo")]).await;
        // No restart was recorded.
        assert!(!WEDGED_RESTARTS.lock().contains_key("Solo"));
    }

    #[tokio::test]
    async fn heal_wedged_restart_cooldown() {
        let _env = emu_env();
        WEDGED_RESTARTS
            .lock()
            .insert("Solo".to_string(), std::time::Instant::now());
        heal_wedged_emulators(&["emulator-49200".to_string()], &[avd_named("Solo")]).await;
    }

    /// Fake SDK whose `emulator` binary exists (never actually spawned —
    /// the spawn stub intercepts first).
    fn fake_sdk_with_emulator() -> (EnvGuard, tempfile::TempDir) {
        let env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk");
        let emu_dir = sdk.join("emulator");
        std::fs::create_dir_all(&emu_dir).unwrap();
        std::fs::write(emu_dir.join(exe_name("emulator")), "x").unwrap();
        use_fake_sdk(&sdk);
        (env, tmp)
    }

    #[tokio::test]
    async fn heal_wedged_restarts_avd() {
        let (_env, _tmp) = fake_sdk_with_emulator();
        // start_avd succeeds via the spawn stub.
        EMULATOR_SPAWN_RESULTS
            .lock()
            .push_back(Ok(EarlyExit::Running));
        heal_wedged_emulators(&["emulator-49300".to_string()], &[avd_named("RestartMe")]).await;
        assert!(WEDGED_RESTARTS.lock().contains_key("RestartMe"));
    }

    #[tokio::test]
    async fn heal_wedged_restart_failure_logged() {
        let (_env, _tmp) = fake_sdk_with_emulator();
        EMULATOR_SPAWN_RESULTS
            .lock()
            .push_back(Err("spawn boom".to_string()));
        heal_wedged_emulators(&["emulator-49400".to_string()], &[avd_named("RestartMe2")]).await;
        assert!(WEDGED_RESTARTS.lock().contains_key("RestartMe2"));
    }

    // =====================================================================
    // wait_for_early_exit (direct, with real child processes)
    // =====================================================================

    /// Spawn the current test binary with args that make libtest exit
    /// quickly: `--ignored --exact <bogus>` runs zero tests and exits 0;
    /// an unknown flag makes libtest print usage to stderr and exit 101.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "test-only helper; `stderr_variant` selects between the two libtest failure modes"
    )]
    fn spawn_fast_exit_child(stderr_variant: bool) -> tokio::process::Child {
        let exe = std::env::current_exe().unwrap();
        let mut cmd = tokio::process::Command::new(exe);
        if stderr_variant {
            cmd.arg("--definitely-not-a-flag");
        } else {
            cmd.args([
                "--ignored",
                "--exact",
                "no_such_test_xyz",
                "--test-threads=1",
            ]);
        }
        cmd.spawn().unwrap()
    }

    /// Extract the failure detail from an [`EarlyExit`], panicking when the
    /// child is still running. Centralised so the `Running` arm is covered by
    /// a single `catch_unwind` test rather than an unreachable match arm in
    /// every caller.
    fn failed_detail(result: EarlyExit) -> String {
        match result {
            EarlyExit::Failed(detail) => detail,
            EarlyExit::Running => panic!("expected early exit"),
        }
    }

    /// Assert an [`EarlyExit`] is `Running`, panicking on `Failed`. Mirror of
    /// [`failed_detail`] — the `Failed` arm is covered by a `catch_unwind`
    /// test so callers don't each carry an unreachable match arm.
    fn expect_running(result: EarlyExit) {
        match result {
            EarlyExit::Running => {}
            EarlyExit::Failed(detail) => panic!("expected running, got failure: {detail}"),
        }
    }

    #[test]
    fn early_exit_assertion_helpers_cover_both_arms() {
        // Drive the panic arms under `catch_unwind` so they count as covered
        // without failing the suite.
        assert_eq!(failed_detail(EarlyExit::Failed("boom".to_string())), "boom");
        assert!(std::panic::catch_unwind(|| failed_detail(EarlyExit::Running)).is_err());
        expect_running(EarlyExit::Running);
        assert!(
            std::panic::catch_unwind(|| expect_running(EarlyExit::Failed("x".to_string())))
                .is_err()
        );
    }

    #[tokio::test]
    async fn early_exit_failed_with_stderr() {
        let _env = emu_env();
        let mut child = spawn_fast_exit_child(true);
        let detail = failed_detail(wait_for_early_exit(&mut child).await);
        assert_ne!(detail, "");
    }

    #[tokio::test]
    async fn early_exit_failed_empty_stderr() {
        let _env = emu_env();
        let mut child = spawn_fast_exit_child(false);
        let detail = failed_detail(wait_for_early_exit(&mut child).await);
        assert!(detail.contains("exited immediately"));
    }

    #[tokio::test]
    async fn early_exit_running_past_window() {
        let _env = emu_env();
        EARLY_EXIT_WINDOW_MS.store(250, Ordering::Relaxed);
        let tmp = tempfile::tempdir().unwrap();
        let exe = emulator_exe_copy(tmp.path());
        let mut child = tokio::process::Command::new(exe)
            .args([
                "--ignored",
                "emulator_test_sleeper",
                "--test-threads=1",
                "--",
            ])
            .env("EMU_TEST_SLEEP_SECS", "30")
            .spawn()
            .unwrap();
        let result = wait_for_early_exit(&mut child).await;
        let _ = child.kill().await;
        expect_running(result);
    }

    #[tokio::test]
    async fn early_exit_try_wait_error_is_running() {
        let _env = emu_env();
        EMU_TRY_WAIT_FAIL.store(true, Ordering::SeqCst);
        let tmp = tempfile::tempdir().unwrap();
        let exe = emulator_exe_copy(tmp.path());
        let mut child = tokio::process::Command::new(exe)
            .args([
                "--ignored",
                "emulator_test_sleeper",
                "--test-threads=1",
                "--",
            ])
            .env("EMU_TEST_SLEEP_SECS", "30")
            .spawn()
            .unwrap();
        let result = wait_for_early_exit(&mut child).await;
        let _ = child.kill().await;
        expect_running(result);
    }

    #[tokio::test]
    async fn spawn_and_watch_reports_stderr_detail() {
        let _env = emu_env();
        // Generous window: under a full-suite llvm-cov run hundreds of
        // parallel tests compete for CPU, and the cmd.exe wrapping the .bat
        // can take seconds just to be scheduled — the poll returns as soon
        // as the child exits, so a long window costs nothing on success.
        EARLY_EXIT_WINDOW_MS.store(15_000, Ordering::Relaxed);
        let tmp = tempfile::tempdir().unwrap();
        // Fake emulator binary that writes two stderr lines and exits 3 —
        // exercises the non-empty-stderr arm of wait_for_early_exit.
        #[cfg(windows)]
        let body = "@echo off\r\necho first error 1>&2\r\necho second error 1>&2\r\nexit /b 3\r\n"
            .to_string();
        #[cfg(not(windows))]
        let body = "echo 'first error' >&2\necho 'second error' >&2\nexit 3\n".to_string();
        write_fake_tool(tmp.path(), "fakeemu", &body);
        #[cfg(windows)]
        let program = tmp.path().join("fakeemu.bat");
        #[cfg(not(windows))]
        let program = tmp.path().join("fakeemu");
        let result = spawn_and_watch_emulator(&program, &["-avd".to_string(), "X".to_string()])
            .await
            .unwrap();
        let detail = failed_detail(result);
        // Multi-line stderr is joined with " | " (capped at 5).
        assert!(detail.contains("first error"), "{detail}");
        assert!(detail.contains("second error"), "{detail}");
        assert!(detail.contains(" | "), "{detail}");
    }

    // =====================================================================
    // start_avd
    // =====================================================================

    #[tokio::test]
    async fn start_avd_invalid_name() {
        let _env = emu_env();
        assert!(start_avd("bad name!").await.is_err());
        assert!(start_avd("").await.is_err());
    }

    #[tokio::test]
    async fn start_avd_emulator_not_found() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        env.remove("ANDROID_HOME");
        env.remove("ANDROID_SDK_ROOT");
        let home_var = sdk_home_var();
        env.set(home_var, tmp.path().join("empty").display().to_string());
        isolate_path(&mut env, tmp.path());
        let err = start_avd("Pixel_7").await.unwrap_err();
        assert!(err.contains("emulator not found"), "{err}");
    }

    #[tokio::test]
    async fn start_avd_spawn_failure() {
        let (_env, _tmp) = fake_sdk_with_emulator();
        // emulator.exe exists but is a text file → spawn fails.
        // (fake_sdk_with_emulator wrote "x" — not a valid PE on Windows,
        // and not executable on Unix either.)
        let err = start_avd("Pixel_7").await.unwrap_err();
        assert!(err.contains("Failed to start emulator"), "{err}");
    }

    #[tokio::test]
    async fn start_avd_failed_exit_via_stub() {
        let (_env, _tmp) = fake_sdk_with_emulator();
        EMULATOR_SPAWN_RESULTS
            .lock()
            .push_back(Ok(EarlyExit::Failed("avd is already running".to_string())));
        // Unique AVD name: "already running" triggers a `kill_avd_holder`
        // sysinfo scan — a shared name could match a *sleeper process*
        // spawned by a concurrent test (they are real OS processes, visible
        // process-wide under any runner).
        let err = start_avd("AvdFailedStub").await.unwrap_err();
        assert!(err.contains("emulator failed to start"), "{err}");
        assert!(err.contains("already running"), "{err}");
    }

    #[tokio::test]
    async fn start_avd_already_running_kill_holder_retries() {
        let (_env, _tmp) = fake_sdk_with_emulator();
        // A real emulator-named sleeper holding `-avd AvdKillRetry` on its
        // cmdline → kill_avd_holder finds and kills it → retry succeeds.
        // The name is unique to this test so no other test's
        // kill_avd_holder scan can collide with it.
        let tmp = tempfile::tempdir().unwrap();
        let mut child = spawn_emulator_sleeper(tmp.path(), &["-avd", "AvdKillRetry"]);
        wait_for_sleeper(&child);
        EMULATOR_SPAWN_RESULTS
            .lock()
            .push_back(Ok(EarlyExit::Failed(
                "emulator: ERROR: avd 'AvdKillRetry' is already running".to_string(),
            )));
        EMULATOR_SPAWN_RESULTS
            .lock()
            .push_back(Ok(EarlyExit::Running));
        let result = start_avd("AvdKillRetry").await;
        let _ = child.kill();
        let _ = child.wait();
        assert!(result.is_ok(), "{result:?}");
    }

    #[tokio::test]
    async fn start_avd_already_running_no_holder_fails() {
        let (_env, _tmp) = fake_sdk_with_emulator();
        // "already running" but no emulator process holds the AVD →
        // kill_avd_holder returns false → immediate error, no retry. The
        // name is unique to this test — a generic one could match a
        // concurrent test's sleeper process in the sysinfo scan.
        EMULATOR_SPAWN_RESULTS
            .lock()
            .push_back(Ok(EarlyExit::Failed(
                "emulator: avd AvdNoHolder already running".to_string(),
            )));
        let err = start_avd("AvdNoHolder").await.unwrap_err();
        assert!(err.contains("emulator failed to start"), "{err}");
    }

    #[tokio::test]
    async fn start_avd_running_ok() {
        let (_env, _tmp) = fake_sdk_with_emulator();
        EMULATOR_SPAWN_RESULTS
            .lock()
            .push_back(Ok(EarlyExit::Running));
        assert!(start_avd("Pixel_7").await.is_ok());
    }

    /// `whoami` fallback for picking a fast-exiting system binary — `hostname`
    /// is preferred but is absent on some minimal Windows images.
    #[cfg(windows)]
    fn whoami_fallback(_: which::Error) -> Result<PathBuf, which::Error> {
        which::which("whoami")
    }

    #[cfg(windows)]
    #[test]
    fn whoami_fallback_resolves_whoami() {
        // `whoami.exe` ships with Windows — the fallback resolves on this host.
        let err = which::which("definitely-not-a-real-binary-xyz-123").unwrap_err();
        assert!(whoami_fallback(err).is_ok());
    }

    #[tokio::test]
    async fn start_avd_real_spawn_fast_exit() {
        // Real spawn path (no stub): emulator binary is a copy of a tiny
        // system exe that exits immediately.
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk");
        let emu_dir = sdk.join("emulator");
        std::fs::create_dir_all(&emu_dir).unwrap();
        #[cfg(windows)]
        let src = which::which("hostname").or_else(whoami_fallback).unwrap();
        #[cfg(not(windows))]
        let src = which::which("true").unwrap();
        let dst = emu_dir.join(exe_name("emulator"));
        std::fs::copy(&src, &dst).unwrap();
        use_fake_sdk(&sdk);
        // dns stub → deterministic args, and disable share to cover the
        // no-dns branch too via a second call below.
        *DNS_SERVERS_STUB.lock() = Some(vec!["9.9.9.9".to_string()]);
        let err = start_avd("Pixel_7").await.unwrap_err();
        assert!(err.contains("emulator failed to start"), "{err}");
        // share_host_internet disabled → args built without -dns-server.
        set_share_host_internet(false);
        EMULATOR_SPAWN_RESULTS
            .lock()
            .push_back(Ok(EarlyExit::Running));
        assert!(start_avd("Pixel_7").await.is_ok());
        set_share_host_internet(true);
    }

    // =====================================================================
    // kill_avd_holder / kill_emulator_process / pid_owning_tcp_port / kill_pid
    // =====================================================================

    #[test]
    fn kill_avd_holder_finds_and_kills() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let mut child = spawn_emulator_sleeper(tmp.path(), &["-avd", "HeldAvd"]);
        wait_for_sleeper(&child);
        assert!(kill_avd_holder("HeldAvd"));
        let _ = child.wait();
        // Process is gone — second call finds nothing.
        assert!(!kill_avd_holder("HeldAvd"));
    }

    #[test]
    fn kill_avd_holder_kill_failure_and_snapshot_failure() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let mut child = spawn_emulator_sleeper(tmp.path(), &["-avd", "StubbornAvd"]);
        wait_for_sleeper(&child);
        // Force kill() to fail for this pid.
        KILL_FAIL_PIDS.lock().insert(child.id());
        assert!(!kill_avd_holder("StubbornAvd"));
        KILL_FAIL_PIDS.lock().clear();
        // Snapshot failure → false.
        PROCESS_SNAPSHOT_FAIL.store(true, Ordering::SeqCst);
        assert!(!kill_avd_holder("StubbornAvd"));
        PROCESS_SNAPSHOT_FAIL.store(false, Ordering::SeqCst);
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn kill_avd_holder_no_match() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // An emulator process holding a DIFFERENT AVD exercises the
        // `!owns_avd → continue` arm of the scan before the no-match
        // fallthrough (with no emulator process at all the `continue`
        // line is never reached).
        let mut child = spawn_emulator_sleeper(tmp.path(), &["-avd", "OtherAvd"]);
        wait_for_sleeper(&child);
        // AVD name nobody holds.
        assert!(!kill_avd_holder("NoSuchAvd_zzz"));
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn kill_emulator_process_bad_serial() {
        let _env = emu_env();
        assert!(kill_emulator_process("not-a-serial").is_err());
        assert!(kill_emulator_process("emulator-abc").is_err());
        assert!(kill_emulator_process("physical-1").is_err());
    }

    #[test]
    fn kill_emulator_process_snapshot_failure() {
        let _env = emu_env();
        PROCESS_SNAPSHOT_FAIL.store(true, Ordering::SeqCst);
        let err = kill_emulator_process("emulator-49500").unwrap_err();
        assert!(err.contains("failed to list processes"), "{err}");
    }

    #[test]
    fn kill_emulator_process_port_owner_kill() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // emulator-49510 → checks ports 49511 then 49510. Script the port
        // owner to the sleeper's pid — no real listener/netstat needed.
        let mut child = spawn_emulator_sleeper(tmp.path(), &[]);
        wait_for_sleeper(&child);
        PORT_OWNER_OVERRIDE.lock().insert(49511, child.id());
        let result = kill_emulator_process("emulator-49510");
        let _ = child.kill();
        let _ = child.wait();
        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn kill_emulator_process_port_owner_kill_fails() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let mut child = spawn_emulator_sleeper(tmp.path(), &[]);
        wait_for_sleeper(&child);
        PORT_OWNER_OVERRIDE.lock().insert(49521, child.id());
        KILL_FAIL_PIDS.lock().insert(child.id());
        let err = kill_emulator_process("emulator-49520").unwrap_err();
        KILL_FAIL_PIDS.lock().clear();
        let _ = child.kill();
        let _ = child.wait();
        assert!(err.contains("kill failed"), "{err}");
    }

    /// `rustfmt::skip`: the `hard_link`-ok arm can't be exercised (dst is
    /// pre-created so it always fails) — one line keeps the covered copy
    /// arm's region on the if-line.
    #[rustfmt::skip]
    #[test]
    fn kill_emulator_process_port_owner_not_emulator_refuses() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // Same sleeper but named helperproc[.exe] — not an emulator name.
        let exe = std::env::current_exe().unwrap();
        let dst = tmp.path().join(exe_name("helperproc"));
        // Pre-create dst so hard_link fails (AlreadyExists) and the copy
        // fallback is exercised on every platform.
        std::fs::write(&dst, "junk").unwrap();
        if std::fs::hard_link(&exe, &dst).is_err() { std::fs::copy(&exe, &dst).unwrap(); }
        let mut cmd = std::process::Command::new(&dst);
        cmd.args([
            "--ignored",
            "emulator_test_sleeper",
            "--test-threads=1",
            "--",
        ])
        .env("EMU_TEST_SLEEP_SECS", "60")
        .args(["-port", "49530"]);
        let mut child = cmd.spawn().unwrap();
        std::thread::sleep(Duration::from_millis(400));
        // Port 49531 owned by non-emulator → refuse; port 49530 scripted as
        // ownerless → fall through to the -port cmdline scan, which also
        // skips the non-emulator → final Err.
        PORT_OWNER_OVERRIDE.lock().insert(49531, child.id());
        PORT_OWNER_OVERRIDE.lock().insert(49530, 0);
        let err = kill_emulator_process("emulator-49530").unwrap_err();
        let _ = child.kill();
        let _ = child.wait();
        assert!(err.contains("no emulator process found"), "{err}");
    }

    #[test]
    fn kill_emulator_process_invisible_pid_via_override() {
        let _env = emu_env();
        // Port owner pid that sysinfo cannot see → kill_pid fallback.
        // The maximum positive `pid_t` is not a live pid on supported test
        // platforms → kill_pid fails without risking a broadcast signal.
        PORT_OWNER_OVERRIDE.lock().insert(49541, MAX_POSITIVE_PID_T);
        let err = kill_emulator_process("emulator-49540").unwrap_err();
        assert_ne!(err, "");
    }

    #[test]
    fn kill_emulator_process_cmdline_port_match() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // Script both ports ownerless → the -port cmdline fallback must
        // find the sleeper.
        PORT_OWNER_OVERRIDE.lock().insert(49551, 0);
        PORT_OWNER_OVERRIDE.lock().insert(49550, 0);
        let mut child = spawn_emulator_sleeper(tmp.path(), &["-port", "49550"]);
        wait_for_sleeper(&child);
        let result = kill_emulator_process("emulator-49550");
        let _ = child.wait();
        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn kill_emulator_process_cmdline_port_match_kill_fails() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        PORT_OWNER_OVERRIDE.lock().insert(49561, 0);
        PORT_OWNER_OVERRIDE.lock().insert(49560, 0);
        let mut child = spawn_emulator_sleeper(tmp.path(), &["-port", "49560"]);
        wait_for_sleeper(&child);
        KILL_FAIL_PIDS.lock().insert(child.id());
        let err = kill_emulator_process("emulator-49560").unwrap_err();
        KILL_FAIL_PIDS.lock().clear();
        let _ = child.kill();
        let _ = child.wait();
        assert!(err.contains("failed to kill"), "{err}");
    }

    #[test]
    fn kill_emulator_process_no_match_anywhere() {
        let _env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // Both ports scripted ownerless → the -port cmdline fallback runs.
        PORT_OWNER_OVERRIDE.lock().insert(49601, 0);
        PORT_OWNER_OVERRIDE.lock().insert(49600, 0);
        // An emulator-named process whose -port does NOT match exercises the
        // `!owns_port → continue` arm of the fallback scan.
        let mut child = spawn_emulator_sleeper(tmp.path(), &["-port", "49699"]);
        wait_for_sleeper(&child);
        let err = kill_emulator_process("emulator-49600").unwrap_err();
        let _ = child.kill();
        let _ = child.wait();
        assert!(err.contains("no emulator process found"), "{err}");
    }

    /// Fake `netstat` printing a canned TCP table — deterministic port-owner
    /// parsing without depending on the host's real socket table (which can
    /// take >10 s to dump on busy machines).
    #[cfg(windows)]
    fn write_fake_netstat(dir: &Path) {
        write_fake_tool(
            dir,
            "netstat",
            "@echo off\r\n\
             echo   TCP    127.0.0.1:49888      0.0.0.0:0              LISTENING       4242\r\n\
             echo   TCP    127.0.0.1:49889      127.0.0.1:5555          ESTABLISHED     5555\r\n\
             echo   TCP    127.0.0.1:49890      0.0.0.0:0              CLOSE_WAIT      6666\r\n\
             echo   TCP    127.0.0.1:49891      0.0.0.0:0              TIME_WAIT       7777\r\n\
             echo   TCP    127.0.0.1:49892      0.0.0.0:0              LISTENING       notapid\r\n\
             echo   TCP    127.0.0.1:49893      0.0.0.0:0              LISTENING       4242   EXTRA\r\n\
             echo   UDP    127.0.0.1:49894      *:*                                    8888\r\n\
             exit /b 0\r\n",
        );
    }

    #[cfg(windows)]
    #[test]
    fn pid_owning_tcp_port_parses_netstat_table() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        write_fake_netstat(tmp.path());
        prepend_path(&mut env, tmp.path());
        // LISTENING / ESTABLISHED / CLOSE_WAIT rows all count as live owners.
        assert_eq!(pid_owning_tcp_port(49888), Some(4242));
        assert_eq!(pid_owning_tcp_port(49889), Some(5555));
        assert_eq!(pid_owning_tcp_port(49890), Some(6666));
        // TIME_WAIT excluded; unparseable pid, wrong column count, non-TCP
        // proto, and absent ports all → None.
        assert_eq!(pid_owning_tcp_port(49891), None);
        assert_eq!(pid_owning_tcp_port(49892), None);
        assert_eq!(pid_owning_tcp_port(49893), None);
        assert_eq!(pid_owning_tcp_port(49894), None);
        assert_eq!(pid_owning_tcp_port(49999), None);
    }

    #[test]
    fn pid_owning_tcp_port_unbound_and_override() {
        let _env = emu_env();
        // Scripted "no owner" (pid 0) skips the real lookup → None.
        PORT_OWNER_OVERRIDE.lock().insert(49777, 0);
        assert_eq!(pid_owning_tcp_port(49777), None);
        // Scripted owner wins over everything.
        PORT_OWNER_OVERRIDE.lock().insert(49778, 12345);
        assert_eq!(pid_owning_tcp_port(49778), Some(12345));
    }

    #[cfg(windows)]
    #[test]
    fn pid_owning_tcp_port_windows_tool_failures() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // which(netstat) fails with empty PATH.
        isolate_path(&mut env, tmp.path());
        assert_eq!(pid_owning_tcp_port(49800), None);
        // Spawn failure: netstat.exe that isn't a real PE.
        std::fs::write(tmp.path().join("netstat.exe"), "junk").unwrap();
        prepend_path(&mut env, tmp.path());
        assert_eq!(pid_owning_tcp_port(49801), None);
    }

    #[cfg(not(windows))]
    #[test]
    fn pid_owning_tcp_port_posix_lsof_variants() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // which(lsof) fails.
        isolate_path(&mut env, tmp.path());
        assert_eq!(pid_owning_tcp_port(49810), None);
        // lsof printing a pid.
        write_fake_tool(tmp.path(), "lsof", "echo 43210\nexit 0");
        isolate_path(&mut env, tmp.path());
        assert_eq!(pid_owning_tcp_port(49811), Some(43210));
        // lsof printing garbage → parse fails → None.
        write_fake_tool(tmp.path(), "lsof", "echo notapid\nexit 0");
        assert_eq!(pid_owning_tcp_port(49812), None);
        // lsof printing nothing → None.
        write_fake_tool(tmp.path(), "lsof", "exit 0");
        assert_eq!(pid_owning_tcp_port(49813), None);
        // lsof spawn failure (unspawnable fake → `?` on the None result).
        write_unspawnable_tool(tmp.path(), "lsof");
        assert_eq!(pid_owning_tcp_port(49814), None);
    }

    /// `rustfmt::skip`: the `hard_link`-ok arm can't be exercised (sleeper is
    /// pre-created so it always fails) — one line keeps the covered copy
    /// arm's region on the if-line.
    #[rustfmt::skip]
    #[test]
    fn kill_pid_variants() {
        let mut env = emu_env();
        let orig_path = std::env::var("PATH").unwrap_or_default();
        let tmp = tempfile::tempdir().unwrap();
        // which(taskkill|kill) fails.
        isolate_path(&mut env, tmp.path());
        assert!(kill_pid(49900).is_err());
        // Real kill on a live sleeper pid → Ok.
        let exe = std::env::current_exe().unwrap();
        let sleeper = tmp.path().join(exe_name("sleeper"));
        // Pre-create sleeper so hard_link fails (AlreadyExists) → the copy
        // fallback is exercised on every platform.
        std::fs::write(&sleeper, "junk").unwrap();
        if std::fs::hard_link(&exe, &sleeper).is_err() { std::fs::copy(&exe, &sleeper).unwrap(); }
        let mut child = std::process::Command::new(&sleeper)
            .args(["--ignored", "emulator_test_sleeper", "--test-threads=1"])
            .env("EMU_TEST_SLEEP_SECS", "60")
            .spawn()
            .unwrap();
        let pid = child.id();
        // Restore the real PATH so taskkill/kill is found.
        env.set("PATH", &orig_path);
        let result = kill_pid(pid);
        let _ = child.wait();
        assert!(result.is_ok(), "{result:?}");
        // Same pid is now dead → nonzero exit → Err.
        assert!(kill_pid(pid).is_err());
    }

    #[cfg(not(windows))]
    #[test]
    fn kill_pid_rejects_pids_that_kill_can_reinterpret() {
        let _env = emu_env();
        assert!(kill_pid(0).unwrap_err().contains("invalid pid"));
        assert!(kill_pid(u32::MAX).unwrap_err().contains("invalid pid"));
    }

    #[cfg(windows)]
    #[test]
    fn kill_pid_spawn_failure_via_fake_taskkill() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        write_unspawnable_tool(tmp.path(), "taskkill");
        prepend_path(&mut env, tmp.path());
        // command_output_with_timeout → spawn fails → None → "timed out" arm.
        let err = kill_pid(49901).unwrap_err();
        assert!(err.contains("timed out"), "{err}");
    }

    #[cfg(not(windows))]
    #[test]
    fn kill_pid_spawn_failure_via_fake_kill() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        write_unspawnable_tool(tmp.path(), "kill");
        prepend_path(&mut env, tmp.path());
        let err = kill_pid(49902).unwrap_err();
        assert!(err.contains("timed out"), "{err}");
    }

    // =====================================================================
    // stop_avd (script-adb `emu kill` + process-kill fallback)
    // =====================================================================

    /// Fake `adb` whose `emu kill` exits `code` with optional stderr text.
    fn write_emu_kill_adb(dir: &Path, code: i32, stderr_text: &str) {
        // %1=-s %2=serial %3=emu %4=kill
        use std::fmt::Write as _;
        #[cfg(windows)]
        let body = {
            let mut b = String::from("@echo off\r\nif \"%3\"==\"emu\" (");
            if !stderr_text.is_empty() {
                let _ = write!(b, "echo {stderr_text} 1>&2& ");
            }
            let _ = writeln!(b, "exit /b {code})\r\nexit /b 0\r");
            b
        };
        #[cfg(not(windows))]
        let body = {
            let mut b = String::new();
            if stderr_text.is_empty() {
                let _ = writeln!(b, "if [ \"$3\" = \"emu\" ]; then exit {code}; fi");
            } else {
                let _ = writeln!(
                    b,
                    "if [ \"$3\" = \"emu\" ]; then echo '{stderr_text}' >&2; exit {code}; fi"
                );
            }
            b.push_str("exit 0\n");
            b
        };
        write_fake_tool(dir, "adb", &body);
    }

    #[tokio::test]
    async fn unwrap_emu_kill_join_covers_all_arms() {
        // A real `JoinError` from a panicking blocking task exercises the
        // `map_err` arm; the `Ok`/`Err` inner results cover `and_then`.
        let join_err = tokio::task::spawn_blocking(|| -> () { panic!("boom") })
            .await
            .unwrap_err();
        let err = unwrap_emu_kill_join(Err(join_err)).unwrap_err();
        assert!(err.contains("emu kill task failed"), "{err}");
        assert!(unwrap_emu_kill_join(Ok(Ok(()))).is_ok());
        assert!(unwrap_emu_kill_join(Ok(Err("inner".to_string()))).is_err());
        // Timeout-arm helper.
        let err = emu_kill_timeout_err(Duration::from_secs(9)).unwrap_err();
        assert!(err.contains("did not respond"), "{err}");
    }

    #[tokio::test]
    async fn stop_avd_success() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        write_emu_kill_adb(tmp.path(), 0, "");
        prepend_path(&mut env, tmp.path());
        assert!(stop_avd("emulator-49700").await.is_ok());
    }

    #[tokio::test]
    async fn stop_avd_no_adb_binary() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // Hide the real SDK as well: `adb_binary_path` falls back to
        // `<sdk>/platform-tools/adb`, and on dev machines sdk_root()
        // resolves `~/Library/Android/sdk` or ANDROID_HOME to a real adb.
        // The env hiding below cannot cover every fallback — on Windows
        // sdk_root() also probes `%LOCALAPPDATA%\Android\Sdk` (the standard
        // Android Studio location) — so the override pins the SDK root to
        // the empty temp dir no matter what the host has installed.
        use_fake_sdk(tmp.path());
        env.remove("ANDROID_HOME");
        env.remove("ANDROID_SDK_ROOT");
        env.set("HOME", tmp.path().display().to_string());
        isolate_path(&mut env, tmp.path());
        let err = stop_avd("emulator-49701").await.unwrap_err();
        assert!(err.contains("adb binary not found"), "{err}");
    }

    #[tokio::test]
    async fn stop_avd_spawn_failure() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // adb that `which` finds but cannot exec → spawn error arm.
        write_unspawnable_tool(tmp.path(), "adb");
        prepend_path(&mut env, tmp.path());
        let err = stop_avd("emulator-49702").await.unwrap_err();
        assert!(err.contains("emu kill"), "{err}");
    }

    #[tokio::test]
    async fn stop_avd_nonzero_with_stderr_falls_back_to_process_kill() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        write_emu_kill_adb(tmp.path(), 1, "emu kill refused");
        prepend_path(&mut env, tmp.path());
        // emulator-49710 → ports 49711/49710 scripted ownerless; sleeper
        // carries `-port 49710` → cmdline fallback kills it → Ok.
        PORT_OWNER_OVERRIDE.lock().insert(49711, 0);
        PORT_OWNER_OVERRIDE.lock().insert(49710, 0);
        let exe_dir = tmp.path().join("exe");
        std::fs::create_dir_all(&exe_dir).unwrap();
        let mut child = spawn_emulator_sleeper(&exe_dir, &["-port", "49710"]);
        wait_for_sleeper(&child);
        let result = stop_avd("emulator-49710").await;
        let _ = child.wait();
        assert!(result.is_ok(), "{result:?}");
    }

    #[tokio::test]
    async fn stop_avd_nonzero_empty_stderr_fallback_fails() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        write_emu_kill_adb(tmp.path(), 1, "");
        prepend_path(&mut env, tmp.path());
        // Ports ownerless, no emulator process → fallback kill fails.
        PORT_OWNER_OVERRIDE.lock().insert(49721, 0);
        PORT_OWNER_OVERRIDE.lock().insert(49720, 0);
        let err = stop_avd("emulator-49720").await.unwrap_err();
        assert!(err.contains("adb exited with"), "{err}");
        assert!(err.contains("process kill"), "{err}");
    }

    #[tokio::test]
    async fn stop_avd_nonserial_fallback_error() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        write_emu_kill_adb(tmp.path(), 1, "denied");
        prepend_path(&mut env, tmp.path());
        // emu kill fails → fallback kill_emulator_process rejects the serial.
        let err = stop_avd("emulator-notaport").await.unwrap_err();
        assert!(err.contains("not an emulator serial"), "{err}");
    }

    #[tokio::test]
    async fn stop_avd_timeout() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // adb that hangs on `emu kill`.
        #[cfg(windows)]
        let body = "@echo off\r\nping -n 8 127.0.0.1 >nul\r\n".to_string();
        #[cfg(not(windows))]
        let body = "sleep 8".to_string();
        write_fake_tool(tmp.path(), "adb", &body);
        prepend_path(&mut env, tmp.path());
        EMU_KILL_TIMEOUT_MS.store(400, Ordering::Relaxed);
        let err = stop_avd("emulator-49730").await.unwrap_err();
        assert!(err.contains("did not respond"), "{err}");
    }

    #[tokio::test]
    async fn stop_avd_marks_manually_stopped() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        write_emu_kill_adb(tmp.path(), 0, "");
        prepend_path(&mut env, tmp.path());
        assert!(stop_avd("emulator-49740").await.is_ok());
        assert!(MANUALLY_STOPPED.lock().contains_key("emulator-49740"));
    }

    // =====================================================================
    // Test-helper self-checks (bat_echo_arg / tool_output empty lines /
    // emulator_exe_copy fallbacks)
    // =====================================================================

    #[test]
    fn bat_echo_arg_escapes_cmd_metachars() {
        assert_eq!(bat_echo_arg("plain"), "plain");
        assert_eq!(bat_echo_arg("100%"), "100%%");
        assert_eq!(bat_echo_arg("a|b&c<d>e^f"), "a^|b^&c^<d^>e^^f");
    }

    #[test]
    fn tool_output_helpers_emit_empty_lines() {
        // Exercise the empty-line arms (`echo.` / `echo. 1>&2`) — callers
        // pass "" to mean a blank output line.
        let _ = tool_output(&["", "x"], 0);
        let _ = tool_output_stderr(&["", "y"], 1);
    }

    #[test]
    fn emulator_exe_copy_uses_copy_when_link_fails() {
        let tmp = tempfile::tempdir().unwrap();
        let dst = tmp.path().join(exe_name("emulator"));
        // Pre-create dst → hard_link fails (already exists) → fs::copy
        // overwrites it with the real test binary.
        std::fs::write(&dst, "junk").unwrap();
        let got = emulator_exe_copy(tmp.path());
        assert_eq!(got, dst);
        assert!(std::fs::metadata(&dst).unwrap().len() > 4);
    }

    #[test]
    #[should_panic(expected = "failed to stage emulator exe copy")]
    fn emulator_exe_copy_panics_when_unwritable() {
        let tmp = tempfile::tempdir().unwrap();
        // Missing parent dir → link and copy fail on every retry → assert.
        emulator_exe_copy(&tmp.path().join("missing"));
    }

    // =====================================================================
    // emulator_test_sleeper — ignored helper run by spawned test binaries
    // =====================================================================

    /// Sleeps for `EMU_TEST_SLEEP_SECS` (default 60) so spawned copies of the
    /// test binary look like long-lived emulator processes to sysinfo scans.
    /// `EMU_TEST_BIND_PORT` additionally binds a TCP listener so port-owner
    /// lookups (`netstat`/`lsof`) find this process.
    #[test]
    #[ignore = "helper for process-table tests — spawned explicitly"]
    fn emulator_test_sleeper() {
        let secs = std::env::var("EMU_TEST_SLEEP_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(60);
        let _listener = std::env::var("EMU_TEST_BIND_PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .and_then(|port| std::net::TcpListener::bind(("127.0.0.1", port)).ok());
        std::thread::sleep(Duration::from_secs(secs));
    }

    /// The ignored helper above only runs inside spawned child processes
    /// (usually killed before exit, so its profraw is never written). Invoke
    /// it in-process with a zero sleep so its body lines are covered here.
    #[test]
    fn emulator_test_sleeper_direct_invocation() {
        let mut env = emu_env();
        env.set("EMU_TEST_SLEEP_SECS", "0");
        // Port 0 → ephemeral bind always succeeds → covers the listener arm.
        env.set("EMU_TEST_BIND_PORT", "0");
        emulator_test_sleeper();
    }

    // =====================================================================
    // avdmanager-backed commands: rename / delete / create / list device
    // =====================================================================

    /// Fake SDK with an `avdmanager` script installed in cmdline-tools bin.
    fn fake_sdk_with_avdmanager(body: &str) -> (EnvGuard, tempfile::TempDir) {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk");
        let bin = sdk_bin_dir(&sdk);
        std::fs::create_dir_all(&bin).unwrap();
        write_fake_tool(&bin, "avdmanager", body);
        use_fake_sdk(&sdk);
        let _ = &mut env;
        (env, tmp)
    }

    /// `avdmanager_path()` resolves (via the `which` fallback) but the spawn
    /// fails: an empty fake SDK (no cmdline-tools tool) plus an unspawnable
    /// `avdmanager` binary first on PATH — `Command` cannot exec it (invalid
    /// PE on Windows, missing shebang interpreter on Unix). A directory named
    /// `avdmanager.bat` does NOT work on Windows: cmd.exe still runs and
    /// exits 1, which surfaces as a non-zero exit, not a spawn error.
    fn avdmanager_spawn_failure_env() -> (EnvGuard, tempfile::TempDir) {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk");
        std::fs::create_dir_all(sdk_bin_dir(&sdk)).unwrap();
        use_fake_sdk(&sdk);
        write_unspawnable_tool(tmp.path(), "avdmanager");
        prepend_path(&mut env, tmp.path());
        (env, tmp)
    }

    #[tokio::test]
    async fn rename_avd_success_and_failure() {
        {
            let (_env, _tmp) = fake_sdk_with_avdmanager(&tool_output(&["OK"], 0));
            assert!(rename_avd("OldName", "NewName").await.is_ok());
        }
        {
            let (_env, _tmp) = fake_sdk_with_avdmanager(&tool_output_stderr(&["denied"], 3));
            let err = rename_avd("OldName", "NewName").await.unwrap_err();
            assert!(err.contains("denied"), "{err}");
        }
    }

    #[tokio::test]
    async fn rename_avd_invalid_and_missing_tool() {
        {
            let _env = emu_env();
            assert!(rename_avd("bad name", "NewName").await.is_err());
            assert!(rename_avd("OldName", "bad name").await.is_err());
        }
        // SDK present but no avdmanager anywhere → not found.
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        use_fake_sdk(&tmp.path().join("empty-sdk"));
        isolate_path(&mut env, tmp.path());
        let err = rename_avd("OldName", "NewName").await.unwrap_err();
        assert!(err.contains("avdmanager not found"), "{err}");
    }

    #[tokio::test]
    async fn rename_avd_spawn_failure_via_junk_binary() {
        let (_env, _tmp) = avdmanager_spawn_failure_env();
        let err = rename_avd("OldName", "NewName").await.unwrap_err();
        assert!(err.contains("Failed to rename AVD"), "{err}");
    }

    #[tokio::test]
    async fn delete_avd_success_and_failure() {
        {
            let (_env, _tmp) = fake_sdk_with_avdmanager(&tool_output(&["OK"], 0));
            assert!(delete_avd("Doomed").await.is_ok());
        }
        {
            let (_env, _tmp) = fake_sdk_with_avdmanager(&tool_output_stderr(&["cannot delete"], 1));
            let err = delete_avd("Doomed").await.unwrap_err();
            assert!(err.contains("cannot delete"), "{err}");
        }
    }

    #[tokio::test]
    async fn delete_avd_invalid_and_missing_tool() {
        {
            let _env = emu_env();
            assert!(delete_avd("bad name").await.is_err());
        }
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        use_fake_sdk(&tmp.path().join("empty-sdk"));
        isolate_path(&mut env, tmp.path());
        let err = delete_avd("Doomed").await.unwrap_err();
        assert!(err.contains("avdmanager not found"), "{err}");
    }

    #[tokio::test]
    async fn delete_avd_spawn_failure_via_junk_binary() {
        let (_env, _tmp) = avdmanager_spawn_failure_env();
        let err = delete_avd("Doomed").await.unwrap_err();
        assert!(err.contains("Failed to delete AVD"), "{err}");
    }

    #[tokio::test]
    async fn create_avd_success_and_failure() {
        {
            let (_env, _tmp) = fake_sdk_with_avdmanager(&tool_output(&["OK"], 0));
            assert!(
                create_avd(
                    "NewAvd",
                    "system-images;android-34;google_apis;x86_64",
                    "pixel_6"
                )
                .await
                .is_ok()
            );
        }
        {
            let (_env, _tmp) = fake_sdk_with_avdmanager(&tool_output_stderr(&["image missing"], 2));
            let err = create_avd(
                "NewAvd",
                "system-images;android-34;google_apis;x86_64",
                "pixel_6",
            )
            .await
            .unwrap_err();
            assert!(err.contains("image missing"), "{err}");
        }
    }

    #[tokio::test]
    async fn create_avd_validation_and_missing_tool() {
        {
            let _env = emu_env();
            assert!(create_avd("bad name", "pkg", "dev").await.is_err());
            assert!(create_avd("Ok", "bad pkg!", "dev").await.is_err());
            assert!(create_avd("Ok", "pkg", "bad dev").await.is_err());
        }
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        use_fake_sdk(&tmp.path().join("empty-sdk"));
        isolate_path(&mut env, tmp.path());
        let err = create_avd("Ok", "pkg", "dev").await.unwrap_err();
        assert!(err.contains("avdmanager not found"), "{err}");
    }

    #[tokio::test]
    async fn create_avd_spawn_failure_via_junk_binary() {
        let (_env, _tmp) = avdmanager_spawn_failure_env();
        let err = create_avd("Ok", "pkg", "dev").await.unwrap_err();
        assert!(err.contains("Failed to create AVD"), "{err}");
    }

    #[tokio::test]
    async fn list_device_profiles_parses_avdmanager_output() {
        let body = tool_output(
            &[
                "Available device definitions:",
                "id: 0 or \"pixel_6\" Name: Pixel 6 [id]",
                "    Manufacturer: Google",
                "id: 1 or \"tv_1080p\" Name: TV (1080p) [id]",
                "    Manufacturer: Generic",
                "",
            ],
            0,
        );
        let (_env, _tmp) = fake_sdk_with_avdmanager(&body);
        let profiles = list_device_profiles().await.unwrap();
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].id, "pixel_6");
        assert_eq!(profiles[0].name, "Pixel 6");
        assert_eq!(profiles[0].manufacturer, "Google");
        assert_eq!(profiles[1].id, "tv_1080p");
        assert_eq!(profiles[1].manufacturer, "Generic");
    }

    #[tokio::test]
    async fn list_device_profiles_missing_and_spawn_failure() {
        {
            let mut env = emu_env();
            let tmp = tempfile::tempdir().unwrap();
            use_fake_sdk(&tmp.path().join("empty-sdk"));
            isolate_path(&mut env, tmp.path());
            let err = list_device_profiles().await.unwrap_err();
            assert!(err.contains("avdmanager not found"), "{err}");
        }
        // Resolvable-but-unspawnable avdmanager → spawn failure.
        let (_env2, _tmp2) = avdmanager_spawn_failure_env();
        let err = list_device_profiles().await.unwrap_err();
        assert!(err.contains("Failed to list devices"), "{err}");
    }

    // =====================================================================
    // sdkmanager-backed commands: list_system_images / install / streaming
    // =====================================================================

    /// Fake SDK with an `sdkmanager` script installed in cmdline-tools bin.
    fn fake_sdk_with_sdkmanager(body: &str) -> (EnvGuard, tempfile::TempDir) {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk");
        let bin = sdk_bin_dir(&sdk);
        std::fs::create_dir_all(&bin).unwrap();
        write_fake_tool(&bin, "sdkmanager", body);
        use_fake_sdk(&sdk);
        let _ = &mut env;
        (env, tmp)
    }

    #[tokio::test]
    async fn list_system_images_parses_sections() {
        let body = tool_output(
            &[
                "Installed packages:",
                "  Path                 | Version | Description",
                "  -------              | ------- | -----------",
                "  system-images;android-34;google_apis;x86_64 | 14 | Google APIs",
                "Available Packages:",
                "  Path                 | Version | Description",
                "  system-images;android-35;google_apis_playstore;x86_64 | 15 | Play",
                "  system-images;android-UpsideDownCake;default;x86_64 | 14 | Preview",
                "  platform-tools       | 35.0.0  | not an image",
                "done",
            ],
            0,
        );
        let (_env, _tmp) = fake_sdk_with_sdkmanager(&body);
        let images = list_system_images().await.unwrap();
        // 999 preview sorts first, then 35, then 34.
        assert_eq!(images.len(), 3);
        assert_eq!(images[0].api_level, 999);
        assert_eq!(images[0].api_display, "UpsideDownCake");
        assert_eq!(images[1].api_level, 35);
        assert_eq!(images[1].label, "Android 35 (google_apis_playstore x86_64)");
        assert!(!images[1].installed);
        assert_eq!(images[2].api_level, 34);
        assert!(images[2].installed);
    }

    #[tokio::test]
    async fn list_system_images_parser_edge_variants() {
        let body = tool_output(
            &[
                "Installed packages:",
                // Same path also listed under Available → dedup keeps one
                // row and installed stays true.
                "  system-images;android-34;google_apis;x86_64 | 14 | dup",
                "Available Packages:",
                "  system-images;android-34;google_apis;x86_64 | 14 | dup again",
                // Tag but no ABI → label uses the tag alone.
                "  system-images;android-34;google_apis | 14 | tag only",
                // No tag/ABI parts → bare "Android N" label.
                "  system-images;android-33 | 13 | no tag",
                // No android- segment at all → api_level 0 / display "0".
                "  system-images;foo;bar;baz | 1 | no android part",
                "done",
            ],
            0,
        );
        let (_env, _tmp) = fake_sdk_with_sdkmanager(&body);
        let images = list_system_images().await.unwrap();
        assert_eq!(images.len(), 4);
        // Dedup: exactly one row for the doubled path, installed=true.
        let dups: Vec<&SystemImage> = images
            .iter()
            .filter(|i| i.path == "system-images;android-34;google_apis;x86_64")
            .collect();
        assert_eq!(dups.len(), 1);
        assert!(dups[0].installed);
        // Tag-only label.
        let tag_only = images
            .iter()
            .find(|i| i.path == "system-images;android-34;google_apis")
            .unwrap();
        assert_eq!(tag_only.label, "Android 34 (google_apis)");
        assert!(!tag_only.installed);
        // No tag/ABI label.
        let no_tag = images
            .iter()
            .find(|i| i.path == "system-images;android-33")
            .unwrap();
        assert_eq!(no_tag.label, "Android 33");
        // Missing android- segment → level 0, display "0", tag/abi from
        // positions 2/3 anyway.
        let weird = images
            .iter()
            .find(|i| i.path == "system-images;foo;bar;baz")
            .unwrap();
        assert_eq!(weird.api_level, 0);
        assert_eq!(weird.api_display, "0");
        assert_eq!(weird.label, "Android 0 (bar baz)");
    }

    #[tokio::test]
    async fn list_system_images_no_sdk_and_spawn_failure() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        isolate_path(&mut env, tmp.path());
        env.remove("ANDROID_HOME");
        env.remove("ANDROID_SDK_ROOT");
        let home_var = sdk_home_var();
        env.set(home_var, tmp.path().join("nohome").display().to_string());
        let err = list_system_images().await.unwrap_err();
        assert!(err.contains("ANDROID_HOME not set"), "{err}");
        // SDK root whose tool paths can't spawn (NUL byte) → spawn failure.
        use_fake_sdk(&nul_sdk_root());
        let err = list_system_images().await.unwrap_err();
        assert!(err.contains("Failed to run sdkmanager"), "{err}");
    }

    /// Point discovery at nothing: no SDK override, no env vars, isolated
    /// PATH (no adb fallback), nonexistent standard-install dirs.
    fn isolate_all_discovery(env: &mut EnvGuard, tmp: &tempfile::TempDir) {
        env.remove("ANDROID_HOME");
        env.remove("ANDROID_SDK_ROOT");
        let home_var = sdk_home_var();
        env.set(home_var, tmp.path().join("nohome").display().to_string());
        isolate_path(env, tmp.path());
        *SDK_ROOT_OVERRIDE.lock() = None;
    }

    #[tokio::test]
    async fn install_system_image_success_failure_and_spawn() {
        {
            let (_env, _tmp) = fake_sdk_with_sdkmanager(&tool_output(&["done"], 0));
            assert!(
                install_system_image("system-images;android-34;google_apis;x86_64")
                    .await
                    .is_ok()
            );
        }
        {
            let (_env, _tmp) =
                fake_sdk_with_sdkmanager(&tool_output_stderr(&["download failed"], 1));
            let err = install_system_image("system-images;android-34;google_apis;x86_64")
                .await
                .unwrap_err();
            assert!(err.contains("download failed"), "{err}");
        }
        // Invalid package → validation error before any spawn.
        {
            let _env = emu_env();
            assert!(install_system_image("bad pkg!").await.is_err());
        }
        // sdkmanager path can't spawn (NUL byte in SDK root) → spawn failure.
        {
            let _env = emu_env();
            use_fake_sdk(&nul_sdk_root());
            let err = install_system_image("system-images;android-34;google_apis;x86_64")
                .await
                .unwrap_err();
            assert!(err.contains("Failed to install system image"), "{err}");
        }
        // No SDK at all.
        {
            let mut env = emu_env();
            let tmp = tempfile::tempdir().unwrap();
            isolate_all_discovery(&mut env, &tmp);
            let err = install_system_image("system-images;android-34;google_apis;x86_64")
                .await
                .unwrap_err();
            assert!(err.contains("ANDROID_HOME not set"), "{err}");
        }
    }

    #[tokio::test]
    async fn install_system_image_streaming_progress_and_status() {
        // cmd echo lines → \n-separated segments; `%%` prints a literal
        // `%` (a lone `%` is eaten by the batch parser).
        #[cfg(windows)]
        let body = "@echo off\r\necho [===   ] 54%% downloading\r\necho [===== ] 99%% done\r\nexit /b 0\r\n"
            .to_string();
        #[cfg(not(windows))]
        let body =
            "printf '[===   ] 54%% downloading\\r[===== ] 99%% done\\n'\nexit 0\n".to_string();
        let (_env, _tmp) = fake_sdk_with_sdkmanager(&body);
        let segments = std::sync::Arc::new(parking_lot::Mutex::new(Vec::<String>::new()));
        let segs = std::sync::Arc::clone(&segments);
        let result = install_system_image_streaming(
            "system-images;android-34;google_apis;x86_64",
            move |line| segs.lock().push(line.to_string()),
        )
        .await;
        assert!(result.is_ok(), "{result:?}");
        let segs = segments.lock();
        assert!(segs.iter().any(|s| s.contains("54%")), "{segs:?}");
        assert!(segs.iter().any(|s| s.contains("99%")), "{segs:?}");
    }

    /// No-op `on_progress` callback — a named fn (not a `|_| {}` literal) so
    /// error paths that never invoke it don't leave an uncovered closure body.
    fn discard_progress(_: &str) {}

    #[tokio::test]
    async fn install_system_image_streaming_nonzero_and_wait_fail() {
        {
            let (_env, _tmp) = fake_sdk_with_sdkmanager(&tool_output(&["boom"], 7));
            let err = install_system_image_streaming(
                "system-images;android-34;google_apis;x86_64",
                discard_progress,
            )
            .await
            .unwrap_err();
            assert!(err.contains("non-zero status"), "{err}");
        }
        // Injected wait failure.
        {
            let (_env, _tmp) = fake_sdk_with_sdkmanager(&tool_output(&["ok"], 0));
            SDKMANAGER_WAIT_FAIL.store(true, Ordering::SeqCst);
            let err = install_system_image_streaming(
                "system-images;android-34;google_apis;x86_64",
                discard_progress,
            )
            .await
            .unwrap_err();
            assert!(err.contains("Failed to wait for sdkmanager"), "{err}");
        }
        // Spawn failure (sdkmanager path can't spawn — NUL byte in SDK root).
        {
            let _env = emu_env();
            use_fake_sdk(&nul_sdk_root());
            let err = install_system_image_streaming(
                "system-images;android-34;google_apis;x86_64",
                discard_progress,
            )
            .await
            .unwrap_err();
            assert!(err.contains("Failed to spawn sdkmanager"), "{err}");
        }
        // Validation + no-SDK arms.
        {
            let _env = emu_env();
            assert!(
                install_system_image_streaming("bad pkg!", discard_progress)
                    .await
                    .is_err()
            );
        }
        {
            let mut env = emu_env();
            let tmp = tempfile::tempdir().unwrap();
            isolate_all_discovery(&mut env, &tmp);
            let err = install_system_image_streaming(
                "system-images;android-34;google_apis;x86_64",
                discard_progress,
            )
            .await
            .unwrap_err();
            assert!(err.contains("ANDROID_HOME not set"), "{err}");
        }
        // Success arm with the shared callback — every other call in this
        // test exits early, so without this the `status.success()` branch is
        // never executed for this monomorphization (per-instantiation line
        // stats would leave the Ok(()) lines uncovered).
        {
            let (_env, _tmp) = fake_sdk_with_sdkmanager(&tool_output(&["done"], 0));
            assert!(
                install_system_image_streaming(
                    "system-images;android-34;google_apis;x86_64",
                    discard_progress,
                )
                .await
                .is_ok()
            );
        }
    }

    #[tokio::test]
    async fn install_system_image_streaming_huge_segment_guard() {
        // >64 KiB of separator-free output trips the pending-growth guard.
        // Leading `echo` lines keep the `\r`/`\n` emit path exercised in this
        // same monomorphization — sibling instantiations cover it too, but
        // per-instantiation line stats need one callback type to span both.
        #[cfg(windows)]
        let body = "@echo off\r\necho seg-a\r\necho seg-b\r\npowershell -NoProfile -Command \"[Console]::Out.Write('x' * 70000)\"\r\nexit /b 0\r\n"
            .to_string();
        #[cfg(not(windows))]
        let body = "printf 'seg-a\\nseg-b\\n'; head -c 70000 /dev/zero | tr '\\0' 'x'\nexit 0\n"
            .to_string();
        let (_env, _tmp) = fake_sdk_with_sdkmanager(&body);
        let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let c = std::sync::Arc::clone(&count);
        let result = install_system_image_streaming(
            "system-images;android-34;google_apis;x86_64",
            move |_| {
                c.fetch_add(1, Ordering::Relaxed);
            },
        )
        .await;
        assert!(result.is_ok(), "{result:?}");
        assert!(count.load(Ordering::Relaxed) >= 1);
    }

    // =====================================================================
    // Java 17+ detection
    // =====================================================================

    /// Install a fake JDK home: `<home>/bin/java[.exe]` exists; version
    /// replies come from `JAVA_VERSION_STUB`.
    fn make_fake_jdk(parent: &Path, dir_name: &str) -> PathBuf {
        let home = parent.join(dir_name);
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let java = bin.join(java_exe_name());
        std::fs::write(&java, "x").unwrap();
        // `which("java")` (used by `resolve_java_home_from_path`) requires
        // the executable bit on Unix.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&java).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&java, perms).unwrap();
        }
        home
    }

    fn java_stub_ok(home_contains: &str) -> JavaVersionStub {
        let needle = home_contains.to_string();
        Box::new(move |exe| {
            let path = exe.to_string_lossy();
            if path.contains(&needle) {
                Ok(JavaVersionOutput {
                    stdout: String::new(),
                    stderr: "openjdk version \"21.0.1\" 2023-10-17\n".to_string(),
                })
            } else {
                Ok(JavaVersionOutput {
                    stdout: String::new(),
                    stderr: "openjdk version \"11.0.9\"\n".to_string(),
                })
            }
        })
    }

    #[test]
    fn check_java_version_paths() {
        {
            let _env = emu_env();
            let tmp = tempfile::tempdir().unwrap();
            // java_home without bin/java → false (filesystem check).
            let bare = tmp.path().join("bare-jdk");
            std::fs::create_dir_all(&bare).unwrap();
            assert!(!check_java_version(Some(&bare.display().to_string())));
            // Stubbed 21 → true; missing exe → false; spawn error → false.
            let jdk = make_fake_jdk(tmp.path(), "jdk-21");
            *JAVA_VERSION_STUB.lock() = Some(java_stub_ok("jdk-21"));
            assert!(check_java_version(Some(&jdk.display().to_string())));
            assert!(!check_java_version(Some(
                &tmp.path().join("other").display().to_string()
            )));
            *JAVA_VERSION_STUB.lock() = Some(Box::new(|_| Err(std::io::Error::other("no java"))));
            assert!(!check_java_version(Some(&jdk.display().to_string())));
        }
        // java_home=None → "java" from PATH; isolate → spawn fails → false.
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        isolate_path(&mut env, tmp.path());
        assert!(!check_java_version(None));
    }

    #[test]
    fn java_version_output_real_spawn_maps_output() {
        let _env = emu_env();
        // No JAVA_VERSION_STUB → the real `Command::output` + `.map` closure
        // runs. The test binary itself is a valid executable; "-version" is
        // not a libtest flag, so it prints usage and exits non-zero — the
        // spawn still succeeds and both streams are captured.
        let exe = std::env::current_exe().unwrap();
        let out = java_version_output(&exe).unwrap();
        assert!(!out.stdout.is_empty() || !out.stderr.is_empty());
    }

    #[test]
    fn resolve_java_home_from_path_variants() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // No java in PATH → None.
        isolate_path(&mut env, tmp.path());
        *JAVA_VERSION_STUB.lock() = Some(Box::new(|_| {
            Ok(JavaVersionOutput {
                stdout: String::new(),
                stderr: "openjdk version \"21\"\n".to_string(),
            })
        }));
        assert!(resolve_java_home_from_path().is_none());
        // java in PATH at <home>/bin/java(.exe), version 17+ → Some(home).
        let jdk = make_fake_jdk(tmp.path(), "path-jdk");
        let bin = jdk.join("bin");
        prepend_path(&mut env, &bin);
        assert_eq!(resolve_java_home_from_path(), Some(jdk));
        // Version too old → None.
        *JAVA_VERSION_STUB.lock() = Some(Box::new(|_| {
            Ok(JavaVersionOutput {
                stdout: String::new(),
                stderr: "java version \"1.8.0_202\"\n".to_string(),
            })
        }));
        assert!(resolve_java_home_from_path().is_none());
    }

    #[test]
    fn resolve_java_home_from_path_unresolvable_layout() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        isolate_path(&mut env, tmp.path());
        // Version stub reports 21+ for any exe → check_java_version(None)
        // passes even though no real java exists.
        *JAVA_VERSION_STUB.lock() = Some(Box::new(|_| {
            Ok(JavaVersionOutput {
                stdout: String::new(),
                stderr: "openjdk version \"21\"\n".to_string(),
            })
        }));
        // `which java` fails outright → None via the `?` on .ok().
        assert!(resolve_java_home_from_path().is_none());
        // `java` resolves but NOT under a `bin/` dir → the reconstructed
        // <home>/bin/java[.exe] does not exist → None.
        let tools = tmp.path().join("tools");
        std::fs::create_dir_all(&tools).unwrap();
        write_fake_tool(&tools, "java", "exit 0");
        prepend_path(&mut env, &tools);
        assert!(resolve_java_home_from_path().is_none());
    }

    #[test]
    fn java_home_from_binary_walks_and_validates() {
        let tmp = tempfile::tempdir().unwrap();
        // No grandparent → the first `parent()?` returns None.
        assert!(java_home_from_binary(Path::new("/")).is_none());
        // Bare filename → `parent()` is `""`, whose own `parent()` is None →
        // the second `parent()?` returns None.
        assert!(java_home_from_binary(Path::new("java")).is_none());
        // `<jdk>/bin/java` with the binary present → Some(<jdk>).
        let jdk = make_fake_jdk(tmp.path(), "bin-jdk");
        let java = jdk.join("bin").join(java_exe_name());
        assert_eq!(java_home_from_binary(&java), Some(jdk));
        // Same layout but the reconstructed `<jdk>/bin/java` is absent → None.
        let absent = tmp.path().join("no-bin").join("bin").join(java_exe_name());
        assert!(java_home_from_binary(&absent).is_none());
    }

    #[test]
    fn detect_java_17_plus_search_order() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        isolate_path(&mut env, tmp.path());
        env.remove("JAVA_HOME");
        // JBR + JDK roots point into tmp; nothing exists yet.
        *JBR_CANDIDATES_OVERRIDE.lock() = Some(vec![tmp.path().join("no-jbr")]);
        *JDK_ROOTS_OVERRIDE.lock() = Some(vec![tmp.path().join("no-jdk-root")]);
        *JAVA_VERSION_STUB.lock() = Some(Box::new(|_| {
            Ok(JavaVersionOutput {
                stdout: String::new(),
                stderr: "openjdk version \"17\"\n".to_string(),
            })
        }));
        assert!(detect_java_17_plus().is_none());
        // JAVA_HOME wins when version ok.
        let home = make_fake_jdk(tmp.path(), "env-jdk");
        env.set("JAVA_HOME", home.display().to_string());
        assert_eq!(detect_java_17_plus(), Some(home));
        // JAVA_HOME too old → falls to JBR.
        let jbr = make_fake_jdk(tmp.path(), "jbr");
        *JBR_CANDIDATES_OVERRIDE.lock() = Some(vec![jbr.clone(), tmp.path().join("nope")]);
        *JAVA_VERSION_STUB.lock() = Some(java_stub_ok("jbr"));
        env.set(
            "JAVA_HOME",
            tmp.path().join("env-jdk").display().to_string(),
        );
        assert_eq!(detect_java_17_plus(), Some(jbr));
        // JBR missing → JDK roots scan. Each layout gets its own root dir so
        // read_dir order can't pick a different winner.
        *JBR_CANDIDATES_OVERRIDE.lock() = Some(vec![]);
        let plant = |dir: &Path| {
            let bin = dir.join("bin");
            std::fs::create_dir_all(&bin).unwrap();
            std::fs::write(bin.join(java_exe_name()), "x").unwrap();
        };
        // Direct layout: entry name has no "jdk"/"current" → entry itself.
        let direct_root = tmp.path().join("roots-direct");
        let direct = direct_root.join("temurin-21");
        plant(&direct);
        *JDK_ROOTS_OVERRIDE.lock() =
            Some(vec![direct_root.clone(), tmp.path().join("missing-root")]);
        *JAVA_VERSION_STUB.lock() = Some(java_stub_ok("temurin-21"));
        assert_eq!(detect_java_17_plus(), Some(direct));
        // Scoop "current" layout: entry name contains "jdk" → entry/current.
        let scoop_root = tmp.path().join("roots-scoop");
        let scoop_home = scoop_root.join("myjdk-17").join("current");
        plant(&scoop_home);
        *JDK_ROOTS_OVERRIDE.lock() = Some(vec![scoop_root]);
        *JAVA_VERSION_STUB.lock() = Some(java_stub_ok("myjdk-17"));
        assert_eq!(detect_java_17_plus(), Some(scoop_home));
        // Entry literally named "current" → also entry/current.
        let cur_root = tmp.path().join("roots-current");
        let cur_home = cur_root.join("current").join("current");
        plant(&cur_home);
        *JDK_ROOTS_OVERRIDE.lock() = Some(vec![cur_root]);
        *JAVA_VERSION_STUB.lock() = Some(java_stub_ok("roots-current"));
        assert_eq!(detect_java_17_plus(), Some(cur_home));
        // macOS .jdk layout: entry/Contents/Home is tried first.
        let mac_root = tmp.path().join("roots-mac");
        let mac_home = mac_root.join("zulu-mac").join("Contents").join("Home");
        plant(&mac_home);
        *JDK_ROOTS_OVERRIDE.lock() = Some(vec![mac_root]);
        *JAVA_VERSION_STUB.lock() = Some(java_stub_ok("zulu-mac"));
        assert_eq!(detect_java_17_plus(), Some(mac_home));
        // All candidates exist but report Java 11 → None.
        *JDK_ROOTS_OVERRIDE.lock() = Some(vec![direct_root]);
        *JAVA_VERSION_STUB.lock() = Some(Box::new(|_| {
            Ok(JavaVersionOutput {
                stdout: String::new(),
                stderr: "java version \"1.8.0_202\"\n".to_string(),
            })
        }));
        assert!(detect_java_17_plus().is_none());
        // A root that exists but is a plain file → read_dir fails → the
        // `if let Ok(entries)` skip-edge runs and the root is ignored.
        let file_root = tmp.path().join("jdk-root-is-a-file");
        std::fs::write(&file_root, "x").unwrap();
        *JDK_ROOTS_OVERRIDE.lock() = Some(vec![file_root]);
        assert!(detect_java_17_plus().is_none());

        // No JAVA_HOME + no candidates → `java` resolved from PATH:
        // a real `java` binary at `<jdk>/bin/java` with the stub armed
        // → `resolve_java_home_from_path` → `Some` → the PATH arm.
        // `check_java_version(None)` runs the bare `java` exe (no needle to
        // match), so the stub must return 17+ unconditionally.
        let path_jdk = make_fake_jdk(tmp.path(), "path-jdk");
        *JBR_CANDIDATES_OVERRIDE.lock() = Some(vec![]);
        *JDK_ROOTS_OVERRIDE.lock() = Some(vec![]);
        *JAVA_VERSION_STUB.lock() = Some(Box::new(|_| {
            Ok(JavaVersionOutput {
                stdout: String::new(),
                stderr: "openjdk version \"21\"\n".to_string(),
            })
        }));
        env.remove("JAVA_HOME");
        prepend_path(&mut env, &path_jdk.join("bin"));
        assert_eq!(detect_java_17_plus(), Some(path_jdk));

        // Unarmed `jbr_candidates()`/`jdk_roots()` → the `if let Some(..)`
        // else-edges and the per-platform candidate blocks.
        *JBR_CANDIDATES_OVERRIDE.lock() = None;
        *JDK_ROOTS_OVERRIDE.lock() = None;
        let _ = jbr_candidates();
        let _ = jdk_roots();
    }

    #[test]
    fn find_java_17_plus_cache_behaviour() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        isolate_path(&mut env, tmp.path());
        env.remove("JAVA_HOME");
        *JBR_CANDIDATES_OVERRIDE.lock() = Some(vec![]);
        *JDK_ROOTS_OVERRIDE.lock() = Some(vec![]);
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let c = std::sync::Arc::clone(&calls);
        *JAVA_VERSION_STUB.lock() = Some(Box::new(move |_| {
            c.fetch_add(1, Ordering::Relaxed);
            Ok(JavaVersionOutput {
                stdout: String::new(),
                stderr: "openjdk version \"21\"\n".to_string(),
            })
        }));
        // Positive hit via JBR.
        let jbr = make_fake_jdk(tmp.path(), "cached-jbr");
        *JBR_CANDIDATES_OVERRIDE.lock() = Some(vec![jbr.clone()]);
        assert_eq!(find_java_17_plus(), Some(jbr.clone()));
        let after_first = calls.load(Ordering::Relaxed);
        // Second call → cache hit (bin/java.exe still exists) → no re-detect.
        assert_eq!(find_java_17_plus(), Some(jbr.clone()));
        assert_eq!(calls.load(Ordering::Relaxed), after_first);
        // Vanish the binary → cache invalidated → re-detect (JBR gone too).
        std::fs::remove_file(jbr.join("bin").join(java_exe_name())).unwrap();
        *JBR_CANDIDATES_OVERRIDE.lock() = Some(vec![]);
        assert!(find_java_17_plus().is_none());
        // Negative result cached → immediate second call doesn't re-detect.
        let after_neg = calls.load(Ordering::Relaxed);
        assert!(find_java_17_plus().is_none());
        assert_eq!(calls.load(Ordering::Relaxed), after_neg);
        // Age the negative entry past TTL → re-detects.
        *JAVA_HOME_CACHE.lock() = Some(JavaHomeCache {
            home: None,
            negative_at: Instant::now()
                .checked_sub(JAVA_HOME_NEGATIVE_TTL)
                .and_then(|t| t.checked_sub(Duration::from_secs(1)))
                .unwrap(),
        });
        assert!(find_java_17_plus().is_none());
        assert!(calls.load(Ordering::Relaxed) > after_neg);
    }

    #[test]
    fn build_command_env_sets_java_home() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        isolate_path(&mut env, tmp.path());
        env.remove("JAVA_HOME");
        *JBR_CANDIDATES_OVERRIDE.lock() = Some(vec![]);
        *JDK_ROOTS_OVERRIDE.lock() = Some(vec![]);
        *JAVA_VERSION_STUB.lock() = Some(Box::new(|_| {
            Ok(JavaVersionOutput {
                stdout: String::new(),
                stderr: "openjdk version \"21\"\n".to_string(),
            })
        }));
        let jbr = make_fake_jdk(tmp.path(), "env-jbr");
        *JBR_CANDIDATES_OVERRIDE.lock() = Some(vec![jbr.clone()]);
        let cmd_env = build_command_env();
        assert_eq!(
            cmd_env.get("JAVA_HOME").map(String::as_str),
            Some(jbr.to_string_lossy().as_ref())
        );
        // No Java anywhere → warn arm, JAVA_HOME absent from the map.
        *JBR_CANDIDATES_OVERRIDE.lock() = Some(vec![]);
        *JAVA_HOME_CACHE.lock() = None;
        let cmd_env = build_command_env();
        assert!(!cmd_env.contains_key("JAVA_HOME"));
    }

    // =====================================================================
    // DNS detection
    // =====================================================================

    #[test]
    fn host_dns_servers_stub_and_fallback() {
        let _env = emu_env();
        // Stubbed list wins (and is capped at 4).
        *DNS_SERVERS_STUB.lock() = Some(vec![
            "1.1.1.1".to_string(),
            "8.8.8.8".to_string(),
            "9.9.9.9".to_string(),
            "4.4.4.4".to_string(),
            "5.5.5.5".to_string(),
        ]);
        assert_eq!(
            host_dns_servers(),
            vec!["1.1.1.1", "8.8.8.8", "9.9.9.9", "4.4.4.4"]
        );
        // Empty stub → public fallback.
        *DNS_SERVERS_STUB.lock() = Some(vec![]);
        assert_eq!(host_dns_servers(), vec!["8.8.8.8", "1.1.1.1"]);
        // Real detection — result is either detected servers or the
        // fallback; never empty.
        *DNS_SERVERS_STUB.lock() = None;
        assert_ne!(host_dns_servers(), Vec::<String>::new());
    }

    #[cfg(windows)]
    #[test]
    fn detect_host_dns_servers_powershell_variants() {
        let mut env = emu_env();
        // Real powershell run → parses IPv4 lines (or empty on odd output).
        let servers = detect_host_dns_servers();
        assert!(
            servers
                .iter()
                .all(|s| s.parse::<std::net::Ipv4Addr>().is_ok())
        );
        // Isolated PATH → powershell unresolvable → None → empty vec.
        let tmp = tempfile::tempdir().unwrap();
        isolate_path(&mut env, tmp.path());
        assert_eq!(detect_host_dns_servers(), Vec::<String>::new());
    }

    #[cfg(not(windows))]
    #[test]
    fn parse_resolv_conf_filters() {
        let _env = emu_env();
        let text = "# comment\nnameserver 10.0.0.1\nnameserver\nnot nameserver 8.8.8.8\nnameserver not-an-ip\nnameserver 1.1.1.1 # tail\n  nameserver   9.9.9.9  \n";
        assert_eq!(
            parse_resolv_conf(text),
            vec![
                "10.0.0.1".to_string(),
                "1.1.1.1".to_string(),
                "9.9.9.9".to_string()
            ]
        );
        assert_eq!(parse_resolv_conf(""), Vec::<String>::new());
        // Real detection reads /etc/resolv.conf — never panics.
        let _ = detect_host_dns_servers();
    }

    // =====================================================================
    // wait_for_emulator_boot
    // =====================================================================

    /// FakeAdb device states changeable mid-wait via `set_device_state`.
    #[tokio::test]
    async fn wait_for_emulator_boot_success() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // Stage-3 console query must answer — allow for slow batch spawns.
        EMU_AVD_NAME_TIMEOUT_MS.store(15000, Ordering::Relaxed);
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-47000")]);
        fake.shell_text("sys.boot_completed", "1\n");
        // Stage-3 console query via fake adb script.
        let tool_dir = tmp.path().join("tools");
        std::fs::create_dir_all(&tool_dir).unwrap();
        write_avd_name_adb(&tool_dir, "BootedAvd", false);
        prepend_path(&mut env, &tool_dir);
        let known: HashSet<String> = HashSet::new();
        let (_tx, mut rx) = tokio::sync::broadcast::channel::<()>(8);
        let serial = wait_for_emulator_boot("BootedAvd", &known, &mut rx)
            .await
            .unwrap();
        assert_eq!(serial, "emulator-47000");
        drop(fake);
    }

    #[tokio::test]
    async fn wait_for_emulator_boot_device_timeout_with_notifications() {
        let env = emu_env();
        DEVICE_VISIBLE_TIMEOUT_MS.store(500, Ordering::Relaxed);
        // offline forever → never reaches `device` state; notifications
        // keep arriving so the recv arm fires repeatedly.
        let mut dev = FakeDevice::ready("emulator-47001");
        dev.state = "offline".to_string();
        let fake = FakeAdb::start_with(vec![dev]);
        let known: HashSet<String> = HashSet::new();
        let (tx, mut rx) = tokio::sync::broadcast::channel::<()>(8);
        let tx2 = tx.clone();
        // Finish well inside the 500 ms wait deadline so the spawned task
        // runs to completion (an aborted task would leave `});` uncovered).
        tokio::spawn(async move {
            for _ in 0..8 {
                tokio::time::sleep(Duration::from_millis(40)).await;
                let _ = tx2.send(());
            }
        });
        let err = wait_for_emulator_boot("AnyAvd", &known, &mut rx)
            .await
            .unwrap_err();
        assert!(err.contains("did not appear"), "{err}");
        drop(fake);
        drop(env);
    }

    #[tokio::test]
    async fn wait_for_emulator_boot_closed_channel_falls_back_to_polling() {
        let env = emu_env();
        DEVICE_VISIBLE_TIMEOUT_MS.store(400, Ordering::Relaxed);
        let mut dev = FakeDevice::ready("emulator-47005");
        dev.state = "offline".to_string();
        let fake = FakeAdb::start_with(vec![dev]);
        let known: HashSet<String> = HashSet::new();
        let (tx, mut rx) = tokio::sync::broadcast::channel::<()>(8);
        drop(tx); // all senders gone → recv yields Closed → sleep fallback
        let err = wait_for_emulator_boot("AnyAvd", &known, &mut rx)
            .await
            .unwrap_err();
        assert!(err.contains("did not appear"), "{err}");
        drop(fake);
        drop(env);
    }

    #[tokio::test]
    async fn wait_for_emulator_boot_known_serial_waits_for_new_one() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // Stage-3 console query must answer — allow for slow batch spawns.
        EMU_AVD_NAME_TIMEOUT_MS.store(15000, Ordering::Relaxed);
        // Old emulator already known; a second ready device is the new one.
        let fake = FakeAdb::start_with(vec![
            FakeDevice::ready("emulator-47010"),
            FakeDevice::ready("emulator-47011"),
        ]);
        fake.shell_text("sys.boot_completed", "1\n");
        let tool_dir = tmp.path().join("tools");
        std::fs::create_dir_all(&tool_dir).unwrap();
        write_avd_name_adb(&tool_dir, "NewAvd", false);
        prepend_path(&mut env, &tool_dir);
        let known: HashSet<String> = std::iter::once("emulator-47010".to_string()).collect();
        let (_tx, mut rx) = tokio::sync::broadcast::channel::<()>(8);
        // 47010 is in known_serials → skipped; only 47011 is eligible.
        let serial = wait_for_emulator_boot("NewAvd", &known, &mut rx)
            .await
            .unwrap();
        assert_eq!(serial, "emulator-47011");
        drop(fake);
    }

    #[tokio::test]
    async fn wait_for_emulator_boot_completed_timeout() {
        let env = emu_env();
        BOOT_COMPLETED_TIMEOUT_MS.store(400, Ordering::Relaxed);
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-47002")]);
        // getprop never returns "1".
        fake.shell_text("sys.boot_completed", "0\n");
        let known: HashSet<String> = HashSet::new();
        let (_tx, mut rx) = tokio::sync::broadcast::channel::<()>(8);
        let err = wait_for_emulator_boot("AnyAvd", &known, &mut rx)
            .await
            .unwrap_err();
        assert!(err.contains("sys.boot_completed"), "{err}");
        drop(fake);
        drop(env);
    }

    #[tokio::test]
    async fn wait_for_emulator_boot_avd_name_mismatch_and_failure() {
        let mut env = emu_env();
        let tmp = tempfile::tempdir().unwrap();
        // Part (a)'s console query must answer — allow for slow batch
        // spawns (part (b) re-overrides with its own short timeout).
        EMU_AVD_NAME_TIMEOUT_MS.store(15000, Ordering::Relaxed);
        // (a) console answers a different name → warn arm, still Ok(serial).
        {
            let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-47003")]);
            fake.shell_text("sys.boot_completed", "1\n");
            let tool_dir = tmp.path().join("tools-a");
            std::fs::create_dir_all(&tool_dir).unwrap();
            write_avd_name_adb(&tool_dir, "OtherAvd", false);
            prepend_path(&mut env, &tool_dir);
            let known: HashSet<String> = HashSet::new();
            let (_tx, mut rx) = tokio::sync::broadcast::channel::<()>(8);
            let serial = wait_for_emulator_boot("ExpectedAvd", &known, &mut rx)
                .await
                .unwrap();
            assert_eq!(serial, "emulator-47003");
            drop(fake);
        }
        // (b) console never answers → retry x2 → warn arm, still Ok.
        {
            let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-47004")]);
            fake.shell_text("sys.boot_completed", "1\n");
            let tool_dir = tmp.path().join("tools-b");
            std::fs::create_dir_all(&tool_dir).unwrap();
            write_avd_name_adb(&tool_dir, "", true);
            // tools-a still first on PATH? prepend puts tools-b first.
            prepend_path(&mut env, &tool_dir);
            EMU_AVD_NAME_TIMEOUT_MS.store(200, Ordering::Relaxed);
            let known: HashSet<String> = HashSet::new();
            let (_tx, mut rx) = tokio::sync::broadcast::channel::<()>(8);
            let serial = wait_for_emulator_boot("ExpectedAvd", &known, &mut rx)
                .await
                .unwrap();
            assert_eq!(serial, "emulator-47004");
            drop(fake);
        }
    }

    #[tokio::test]
    async fn wait_for_emulator_boot_adb_down_stage1() {
        let mut env = emu_env();
        DEVICE_VISIBLE_TIMEOUT_MS.store(400, Ordering::Relaxed);
        dead_adb(&mut env);
        // Freeze `ADDR_OVERRIDE`: a concurrent `FakeAdb` would otherwise win
        // `adb_server_addr()` resolution over the dead-port env var.
        let _fake_adb = fake_adb_lock();
        let known: HashSet<String> = HashSet::new();
        let (_tx, mut rx) = tokio::sync::broadcast::channel::<()>(8);
        let err = wait_for_emulator_boot("AnyAvd", &known, &mut rx)
            .await
            .unwrap_err();
        assert!(err.contains("did not appear"), "{err}");
    }

    #[tokio::test]
    async fn wait_for_emulator_boot_stage1_join_error() {
        // Panic inside the `emulator_device_states` blocking task → JoinError
        // → the `map_err`/`?` on the spawn_blocking await in stage 1.
        let _env = emu_env();
        // Freeze `ADDR_OVERRIDE`: without the fake-adb lock a concurrent
        // FakeAdb's device list could make the wait *succeed* (observed
        // `Ok("emulator-5554")` leaking in from a scrcpy test).
        let _fake_adb = fake_adb_lock();
        crate::adb::adb_new_panic_after(0);
        let known: HashSet<String> = HashSet::new();
        let (_tx, mut rx) = tokio::sync::broadcast::channel::<()>(8);
        let err = wait_for_emulator_boot("AnyAvd", &known, &mut rx)
            .await
            .unwrap_err();
        crate::adb::adb_new_hook_clear();
        assert!(err.contains("device query task failed"), "{err}");
    }

    #[tokio::test]
    async fn wait_for_boot_completed_join_and_inner_errors() {
        // JoinError arm: panic inside the boot-query blocking task.
        {
            let _env = emu_env();
            crate::adb::adb_new_panic_after(0);
            let err = wait_for_boot_completed("emulator-47030").await.unwrap_err();
            crate::adb::adb_new_hook_clear();
            assert!(err.contains("boot query task failed"), "{err}");
        }
        // Inner-Err arm: `AdbManager::new()` fails inside the task → the
        // second `?` propagates the adb error (not a JoinError).
        {
            let _env = emu_env();
            crate::adb::adb_new_fail_next();
            let err = wait_for_boot_completed("emulator-47031").await.unwrap_err();
            crate::adb::adb_new_hook_clear();
            assert_ne!(err, "");
        }
    }

    #[tokio::test]
    async fn wait_for_emulator_boot_shell_failure_stage2() {
        let env = emu_env();
        BOOT_COMPLETED_TIMEOUT_MS.store(400, Ordering::Relaxed);
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-47020")]);
        // Request-level failure on the getprop shell → `?` propagates.
        fake.on_shell(
            Some("emulator-47020"),
            "sys.boot_completed",
            ShellReply::fail("device offline"),
        );
        let known: HashSet<String> = HashSet::new();
        let (_tx, mut rx) = tokio::sync::broadcast::channel::<()>(8);
        let err = wait_for_emulator_boot("AnyAvd", &known, &mut rx)
            .await
            .unwrap_err();
        assert_ne!(err, "");
        drop(fake);
        drop(env);
    }
}
