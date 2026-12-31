//! Clipboard access for Android devices.
//!
//! Writing is unrestricted on every API level and goes through the running
//! UiAutomator2 server (`POST /session/:id/appium/device/set_clipboard`) —
//! the same path Appium uses. Reading is platform-restricted since Android
//! 10 (API 29): only the foreground app or the active IME can read the
//! clipboard. The supported workaround (also Appium's) is the
//! `io.appium.settings` helper APK, which ships an `AppiumIME` input method:
//! the retrieval flow temporarily switches the default IME to it, broadcasts
//! the retrieval intent at its explicit `ClipboardReceiver` component and
//! restores the original IME. On API < 29 the direct broadcast suffices.

use crate::adb::{AdbManager, AdbResult};

/// io.appium.settings release pinned for clipboard retrieval.
const SETTINGS_VERSION: &str = "8.2.1";
const SETTINGS_ASSET: &str = "settings_apk-debug.apk";
/// SHA-256 of the release asset, verified against the downloaded artifact
/// from `github.com/appium/io.appium.settings/releases/tag/v8.2.1`.
const SETTINGS_APK_SHA256: &str =
    "e4024b3ee348929252bcaf5eb422bcab9e4ace96703499a84f3332281c03375f";
const SETTINGS_PACKAGE: &str = "io.appium.settings";
const SETTINGS_IME: &str = "io.appium.settings/.AppiumIME";
const CLIPBOARD_RECEIVER: &str = "io.appium.settings/.receivers.ClipboardReceiver";
const CLIPBOARD_GET_ACTION: &str = "io.appium.settings.clipboard.get";
const REMOTE_APK: &str = "/data/local/tmp/settings_apk.apk";

fn settings_apk_url() -> String {
    format!(
        "https://github.com/appium/io.appium.settings/releases/download/v{SETTINGS_VERSION}/{SETTINGS_ASSET}"
    )
}

/// Test seam: overrides the cache directory the settings APK is stored in —
/// same pattern as the UiAutomator2 server APK cache.
#[cfg(test)]
static SETTINGS_CACHE_DIR_OVERRIDE: std::sync::OnceLock<std::path::PathBuf> =
    std::sync::OnceLock::new();

fn settings_apk_cache_path() -> std::path::PathBuf {
    #[cfg(test)]
    if let Some(dir) = SETTINGS_CACHE_DIR_OVERRIDE.get() {
        return dir.join(format!("appium-settings-v{SETTINGS_VERSION}.apk"));
    }
    crate::runtime_assets::data_dir().join(format!("appium-settings-v{SETTINGS_VERSION}.apk"))
}

/// Fixed body written for the cached APK in test builds — no network.
#[cfg(test)]
const FAKE_SETTINGS_APK: &[u8] = b"android-mcp fake settings apk";

/// Point the cache at a per-process temp dir and seed the fake APK so the
/// install path runs hermetically — mirrors the uia2 server APK test seam.
#[cfg(test)]
fn prepare_test_settings_cache() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let dir =
            std::env::temp_dir().join(format!("android-mcp-settings-apk-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let _ = SETTINGS_CACHE_DIR_OVERRIDE.set(dir);
    });
}

/// Download (cached, digest-verified) and install the settings APK when it
/// is missing on the device.
fn ensure_settings_apk(adb: &AdbManager, serial: Option<&str>) -> Result<(), String> {
    let probe = adb.shell(serial, &format!("pm path {SETTINGS_PACKAGE}"));
    if probe.success && probe.output.unwrap_or_default().contains("package:") {
        return Ok(());
    }
    #[cfg(test)]
    {
        prepare_test_settings_cache();
        let local = settings_apk_cache_path();
        if !local.exists()
            && let Some(dir) = local.parent()
        {
            let _ = std::fs::create_dir_all(dir);
            std::fs::write(&local, FAKE_SETTINGS_APK)
                .map_err(|e| format!("test apk write: {e}"))?;
        }
    }
    let local = settings_apk_cache_path();
    // In test builds the seeded fake APK is accepted unconditionally — the
    // release digest only verifies real downloads.
    let expected = (!cfg!(test)).then_some(SETTINGS_APK_SHA256);
    crate::runtime_assets::download_cached(&local, &settings_apk_url(), expected)?;
    let push = adb.push(serial, &local.to_string_lossy(), REMOTE_APK);
    if !push.success {
        return Err(push.error.unwrap_or_else(|| "push failed".to_string()));
    }
    let mut result = String::new();
    for flags in ["-r -t -g", "-r -t"] {
        result = adb
            .shell(serial, &format!("pm install {flags} {REMOTE_APK} 2>&1"))
            .output
            .unwrap_or_default();
        if result.contains("Success") {
            break;
        }
    }
    let _ = adb.shell(serial, &format!("rm -f {REMOTE_APK}"));
    if result.contains("Success") {
        log::info!("[clipboard] installed io.appium.settings v{SETTINGS_VERSION}");
        Ok(())
    } else {
        Err(format!("install settings apk failed: {}", result.trim()))
    }
}

/// Numeric SDK level of the device, or `None` when undeterminable (callers
/// then assume a modern, restricted platform).
fn api_level(adb: &AdbManager, serial: Option<&str>) -> Option<u32> {
    adb.shell(serial, "getprop ro.build.version.sdk")
        .output
        .and_then(|out| out.trim().parse::<u32>().ok())
}

/// Extract the base64 payload from the `am broadcast` result line
/// (`Broadcast completed: result=-1, data="…"`). Returns `Some("")` for an
/// empty clipboard (result data present but empty) and `None` when no
/// receiver produced result data at all.
fn parse_broadcast_data(output: &str) -> Option<String> {
    for line in output.lines() {
        let Some(rest) = line.trim_start().strip_prefix("Broadcast completed:") else {
            continue;
        };
        if !rest.contains("result=-1") {
            // result=0 means no receiver answered; other negative/positive
            // codes without data are not a successful retrieval either.
            return None;
        }
        let marker = "data=\"";
        let start = rest.find(marker)? + marker.len();
        let end = rest[start..].find('"')? + start;
        return Some(rest[start..end].to_string());
    }
    None
}

/// Read the device clipboard text.
///
/// Installs the `io.appium.settings` helper on first use; switches the IME
/// only on API 29+ where the platform clipboard-read restriction applies.
/// The original IME is always restored.
///
/// # Errors
///
/// Returns `Err` when the helper cannot be installed or reached, the
/// broadcast yields no clipboard payload, or the payload is malformed.
pub fn get_clipboard_text(adb: &AdbManager, serial: Option<&str>) -> Result<String, String> {
    use base64::Engine;
    ensure_settings_apk(adb, serial)?;

    let needs_ime = api_level(adb, serial).is_none_or(|sdk| sdk >= 29);
    let original_ime = if needs_ime {
        let original = adb
            .shell(serial, "settings get secure default_input_method")
            .output
            .unwrap_or_default()
            .trim()
            .to_string();
        // `ime enable` is idempotent; without it a freshly installed IME
        // cannot be selected.
        let enable = adb.shell(serial, &format!("ime enable {SETTINGS_IME}"));
        if !enable.success {
            return Err(format!(
                "ime enable failed: {}",
                enable.error.unwrap_or_else(|| "unknown".to_string())
            ));
        }
        let set = adb.shell(serial, &format!("ime set {SETTINGS_IME}"));
        if !set.success {
            return Err(format!(
                "ime set failed: {}",
                set.error.unwrap_or_else(|| "unknown".to_string())
            ));
        }
        Some(original)
    } else {
        None
    };

    let broadcast = adb.shell(
        serial,
        &format!("am broadcast -n {CLIPBOARD_RECEIVER} -a {CLIPBOARD_GET_ACTION}"),
    );

    // Restore the original IME no matter how the broadcast went — leaving
    // the device on the empty AppiumIME keyboard would break user input.
    if let Some(original) = original_ime
        && !original.is_empty()
    {
        let restore = adb.shell(serial, &format!("ime set {original}"));
        if !restore.success {
            log::warn!("[clipboard] failed to restore IME {original}");
        }
    }

    if !broadcast.success {
        return Err(broadcast
            .error
            .unwrap_or_else(|| "broadcast failed".to_string()));
    }
    let output = broadcast.output.unwrap_or_default();
    let b64 = parse_broadcast_data(&output)
        .ok_or_else(|| format!("no clipboard data in broadcast result: {}", output.trim()))?;
    if b64.is_empty() {
        return Ok(String::new());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&b64)
        .map_err(|e| format!("clipboard base64 decode: {e}"))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Write the device clipboard through the legacy `clipper` broadcast —
/// a no-op unless a clipper-compatible receiver is installed. Retained as a
/// last-resort fallback for environments with such a receiver.
pub fn set_clipboard_via_broadcast(
    adb: &AdbManager,
    serial: Option<&str>,
    text: &str,
) -> AdbResult {
    // Escape single quotes for the shell wrapper to prevent command injection.
    // Using single quotes around the value prevents $ ` " \ expansion.
    let escaped = text.replace('\'', "'\\''");
    adb.shell(
        serial,
        &format!("am broadcast -a clipper.set -e text '{escaped}'"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_broadcast_data_extracts_base64_payload() {
        let output = "Broadcasting: Intent { act=io.appium.settings.clipboard.get }\n\
                      Broadcast completed: result=-1, data=\"Y2xpcA==\"\n";
        assert_eq!(parse_broadcast_data(output), Some("Y2xpcA==".to_string()));
    }

    #[test]
    fn parse_broadcast_data_empty_clipboard_is_some_empty() {
        let output = "Broadcast completed: result=-1, data=\"\"";
        assert_eq!(parse_broadcast_data(output), Some(String::new()));
    }

    #[test]
    fn parse_broadcast_data_no_receiver_is_none() {
        // result=0 — the implicit-broadcast shape: nobody answered.
        let output = "Broadcasting: Intent { act=x }\nBroadcast completed: result=0\n";
        assert_eq!(parse_broadcast_data(output), None);
        // No completion line at all.
        assert_eq!(parse_broadcast_data("Broadcasting: Intent { act=x }"), None);
        // Result without data.
        assert_eq!(parse_broadcast_data("Broadcast completed: result=-1"), None);
    }

    #[test]
    fn parse_broadcast_data_ignores_noise_lines() {
        let output = "noise\nBroadcast completed: result=-1, data=\"QQ==\"\nmore";
        assert_eq!(parse_broadcast_data(output), Some("QQ==".to_string()));
    }
}
