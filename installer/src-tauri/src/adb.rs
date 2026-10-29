//! ADB platform-tools detection and downloader for the installer.
//!
//! Checks whether `adb` is available on the system PATH. If not, downloads
//! the official Google platform-tools archive for the current platform,
//! extracts it to a persistent directory, and returns the path to the
//! `adb` binary.

use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{Emitter, Window};

const WINDOWS_URL: &str =
    "https://dl.google.com/android/repository/platform-tools-latest-windows.zip";
const MACOS_URL: &str = "https://dl.google.com/android/repository/platform-tools-latest-darwin.zip";
const LINUX_URL: &str = "https://dl.google.com/android/repository/platform-tools-latest-linux.zip";

const fn platform_url() -> &'static str {
    if cfg!(target_os = "windows") {
        WINDOWS_URL
    } else if cfg!(target_os = "macos") {
        MACOS_URL
    } else {
        LINUX_URL
    }
}

fn default_install_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var("USERPROFILE")
            .ok()
            .map(|home| Path::new(&home).join(".android-ui-mcp-server").join("adb"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var("HOME")
            .ok()
            .map(|home| Path::new(&home).join(".android-ui-mcp-server").join("adb"))
    }
}

const fn adb_binary_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "adb.exe"
    } else {
        "adb"
    }
}

/// Result of an ADB availability check.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AdbCheckResult {
    /// Whether `adb` was found on the system PATH.
    pub(crate) found: bool,
    /// Resolved path to the `adb` binary (if found).
    pub(crate) path: Option<String>,
    /// Path where ADB would be installed if downloaded.
    pub(crate) download_path: Option<String>,
}

/// Check whether `adb` is available on the system PATH.
pub(crate) fn check_adb() -> AdbCheckResult {
    let found = which::which("adb").ok();
    let path = found.as_ref().map(|p| p.to_string_lossy().into_owned());
    let download_path = default_install_dir()
        .map(|d| d.join("platform-tools").join(adb_binary_name()))
        .map(|p| p.to_string_lossy().into_owned());
    AdbCheckResult {
        found: found.is_some(),
        path,
        download_path,
    }
}

/// Progress event emitted to the frontend during ADB download.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AdbDownloadProgress {
    stage: String,
    percent: u64,
    message: String,
}

/// Download the official platform-tools zip, extract it, and return the
/// path to the `adb` binary. Progress is emitted to the frontend via
/// Tauri events.
pub(crate) fn download_adb(window: &Window) -> Result<String, String> {
    use std::io::Read;

    let install_dir = default_install_dir().ok_or("Could not determine install directory")?;
    std::fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Failed to create install directory: {e}"))?;

    let zip_path = install_dir.join("platform-tools.zip");

    let _ = window.emit(
        "adb-download-progress",
        AdbDownloadProgress {
            stage: "downloading".to_string(),
            percent: 0,
            message: "Downloading platform-tools...".to_string(),
        },
    );

    // Use a blocking HTTP client since we're already in spawn_blocking.
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {e}"))?;

    let response = client
        .get(platform_url())
        .send()
        .map_err(|e| format!("Failed to download platform-tools: {e}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "Download failed with status: {}",
            response.status()
        ));
    }

    let total = response.content_length();
    let mut zip_file =
        std::fs::File::create(&zip_path).map_err(|e| format!("Failed to create zip file: {e}"))?;

    let mut response = response;
    let mut downloaded: u64 = 0;
    let mut last_percent: u64 = 0;

    let mut buf = [0u8; 8192];
    loop {
        let n = response
            .read(&mut buf)
            .map_err(|e| format!("Download stream error: {e}"))?;
        if n == 0 {
            break;
        }
        std::io::Write::write_all(&mut zip_file, &buf[..n])
            .map_err(|e| format!("Failed to write zip chunk: {e}"))?;
        downloaded += u64::try_from(n).expect("usize always fits in u64");
        if let Some(t) = total {
            let percent = (downloaded * 100) / t.max(1);
            if percent != last_percent {
                last_percent = percent;
                let _ = window.emit(
                    "adb-download-progress",
                    AdbDownloadProgress {
                        stage: "downloading".to_string(),
                        percent,
                        message: format!("Downloaded {downloaded} / {t} bytes"),
                    },
                );
            }
        }
    }
    drop(zip_file);

    let _ = window.emit(
        "adb-download-progress",
        AdbDownloadProgress {
            stage: "extracting".to_string(),
            percent: 0,
            message: "Extracting platform-tools...".to_string(),
        },
    );

    let extract_result = extract_zip(&zip_path, &install_dir);
    let _ = std::fs::remove_file(&zip_path);
    extract_result?;

    let adb_path = install_dir.join("platform-tools").join(adb_binary_name());
    if !adb_path.exists() {
        return Err(format!(
            "ADB binary not found after extraction: {}",
            adb_path.display()
        ));
    }

    let _ = window.emit(
        "adb-download-progress",
        AdbDownloadProgress {
            stage: "done".to_string(),
            percent: 100,
            message: format!("ADB installed to {}", adb_path.display()),
        },
    );

    Ok(adb_path.to_string_lossy().into_owned())
}

fn extract_zip(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file =
        std::fs::File::open(zip_path).map_err(|e| format!("Failed to open zip file: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Failed to read zip archive: {e}"))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed to read zip entry {i}: {e}"))?;
        let Some(entry_path) = entry.enclosed_name() else {
            continue;
        };
        let outpath = dest_dir.join(entry_path);

        if entry.is_symlink() {
            continue;
        }

        if entry.is_dir() {
            std::fs::create_dir_all(&outpath)
                .map_err(|e| format!("Failed to create directory {}: {e}", outpath.display()))?;
        } else {
            if let Some(parent) = outpath.parent() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    format!(
                        "Failed to create parent directory {}: {e}",
                        parent.display()
                    )
                })?;
            }
            let mut outfile = std::fs::File::create(&outpath)
                .map_err(|e| format!("Failed to create file {}: {e}", outpath.display()))?;
            std::io::copy(&mut entry, &mut outfile)
                .map_err(|e| format!("Failed to extract {}: {e}", outpath.display()))?;
        }
    }

    Ok(())
}
