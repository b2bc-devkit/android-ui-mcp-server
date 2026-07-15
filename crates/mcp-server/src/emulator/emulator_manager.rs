//! Emulator (AVD) manager — wraps Android SDK command-line tools.
//!
//! Replaces `src/emulator/emulatorManager.ts`. Discovers the local Android SDK,
//! lists configured AVDs (via `avdmanager list avd`), cross-references them
//! with running emulator instances (via `adb devices` + `adb emu avd name`),
//! and exposes start/stop/rename/delete operations.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::process::Command;

/// A single Android Virtual Device.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmulatorAvd {
    pub name: String,
    pub path: Option<String>,
    pub target: Option<String>,
    pub based: Option<String>,
    pub tag_abi: Option<String>,
    pub running: bool,
}

/// A downloadable system image.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SystemImage {
    pub path: String,
    pub description: String,
}

/// A device profile (from `avdmanager list device`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceProfile {
    pub id: String,
    pub name: String,
    pub manufacturer: String,
}

/// Find the Android SDK root by checking ANDROID_HOME / ANDROID_SDK_ROOT env vars.
fn sdk_root() -> Option<PathBuf> {
    std::env::var_os("ANDROID_HOME")
        .or_else(|| std::env::var_os("ANDROID_SDK_ROOT"))
        .map(PathBuf::from)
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
    let path = sdk
        .join("cmdline-tools")
        .join("latest")
        .join("bin")
        .join("avdmanager.bat");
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
    let path = sdk.join("emulator").join("emulator.exe");
    if path.exists() {
        Some(path)
    } else {
        which::which("emulator").ok()
    }
}

/// List all configured AVDs.
pub async fn list_avds() -> Result<Vec<EmulatorAvd>, String> {
    let avdmanager =
        avdmanager_path().ok_or_else(|| "avdmanager not found. Set ANDROID_HOME.".to_string())?;

    let output = Command::new(&avdmanager)
        .args(["list", "avd"])
        .output()
        .await
        .map_err(|e| format!("Failed to run avdmanager: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_avd_list(&stdout))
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

/// Start an emulator by AVD name.
pub async fn start_avd(name: &str) -> Result<(), String> {
    validate_avd_name(name)?;
    let emulator =
        emulator_path().ok_or_else(|| "emulator not found. Set ANDROID_HOME.".to_string())?;

    // Start emulator in detached mode
    Command::new(&emulator)
        .args(["-avd", name, "-no-snapshot-load"])
        .spawn()
        .map_err(|e| format!("Failed to start emulator: {e}"))?;

    Ok(())
}

/// Stop a running emulator by its serial (e.g. "emulator-5554").
pub async fn stop_avd(serial: &str) -> Result<(), String> {
    let manager = AdbManager::new()?;
    let result = manager.shell(Some(serial), "emu kill");
    if result.success {
        Ok(())
    } else {
        Err(result
            .error
            .unwrap_or_else(|| "Failed to stop emulator".to_string()))
    }
}

/// Rename an AVD.
pub async fn rename_avd(name: &str, new_name: &str) -> Result<(), String> {
    validate_avd_name(name)?;
    validate_avd_name(new_name)?;
    let avdmanager = avdmanager_path().ok_or_else(|| "avdmanager not found".to_string())?;

    let output = Command::new(&avdmanager)
        .args(["move", "avd", "-n", name, "-r", new_name])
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
pub async fn delete_avd(name: &str) -> Result<(), String> {
    validate_avd_name(name)?;
    let avdmanager = avdmanager_path().ok_or_else(|| "avdmanager not found".to_string())?;

    let output = Command::new(&avdmanager)
        .args(["delete", "avd", "-n", name])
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
pub async fn create_avd(name: &str, package: &str, device: &str) -> Result<(), String> {
    validate_avd_name(name)?;
    validate_package_path(package)?;
    validate_avd_name(device)?;
    let avdmanager = avdmanager_path().ok_or_else(|| "avdmanager not found".to_string())?;

    let output = Command::new(&avdmanager)
        .args([
            "create", "avd", "-n", name, "-k", package, "-d", device, "--force",
        ])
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
pub async fn list_system_images() -> Result<Vec<SystemImage>, String> {
    let sdkmanager = {
        let sdk = sdk_root().ok_or_else(|| "ANDROID_HOME not set".to_string())?;
        sdk.join("cmdline-tools")
            .join("latest")
            .join("bin")
            .join("sdkmanager.bat")
    };

    let output = Command::new(&sdkmanager)
        .args(["--list"])
        .output()
        .await
        .map_err(|e| format!("Failed to run sdkmanager: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    // Parse system images from sdkmanager output
    Ok(stdout
        .lines()
        .filter(|line| line.contains("system-images"))
        .map(|line| SystemImage {
            path: line.split_whitespace().next().unwrap_or("").to_string(),
            description: line.trim().to_string(),
        })
        .collect())
}

/// Install a system image.
pub async fn install_system_image(package: &str) -> Result<(), String> {
    validate_package_path(package)?;
    let sdkmanager = {
        let sdk = sdk_root().ok_or_else(|| "ANDROID_HOME not set".to_string())?;
        sdk.join("cmdline-tools")
            .join("latest")
            .join("bin")
            .join("sdkmanager.bat")
    };

    let output = Command::new(&sdkmanager)
        .args([package])
        .output()
        .await
        .map_err(|e| format!("Failed to install system image: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

/// List device profiles.
pub async fn list_device_profiles() -> Result<Vec<DeviceProfile>, String> {
    let avdmanager = avdmanager_path().ok_or_else(|| "avdmanager not found".to_string())?;

    let output = Command::new(&avdmanager)
        .args(["list", "device"])
        .output()
        .await
        .map_err(|e| format!("Failed to list devices: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_device_profiles(&stdout))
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
    // Try to find a quoted string: "..."
    if let Some(start) = line.find('"') {
        if let Some(end) = line[start + 1..].find('"') {
            return Some(line[start + 1..start + 1 + end].to_string());
        }
    }
    // Fall back to the numeric id: "id: 0 or ..."
    let after_id = line.strip_prefix("id:")?.trim();
    let num = after_id.split_whitespace().next()?;
    Some(num.to_string())
}

use crate::adb::AdbManager;
