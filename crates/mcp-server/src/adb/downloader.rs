//! ADB platform-tools downloader for the "Download ADB" UI button.
//!
//! Downloads the official Google platform-tools archive for the current platform,
//! extracts it to a persistent directory, and returns the path to the `adb`
//! binary so the local ADB server can be started.

use futures_util::StreamExt;
use std::path::{Path, PathBuf};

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

/// Download the official platform-tools zip to `install_dir/platform-tools.zip`
/// and extract it so `install_dir/platform-tools/adb` exists.
///
/// `on_progress` is called with `(downloaded, total)` in bytes whenever a chunk
/// is written. `total` may be `None` if the server does not send Content-Length.
pub async fn download_and_extract<F>(on_progress: F) -> Result<PathBuf, String>
where
    F: Fn(u64, Option<u64>) + Send + 'static,
{
    let install_dir = default_install_dir().ok_or("Could not determine install directory")?;
    std::fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Failed to create install directory: {e}"))?;

    let zip_path = install_dir.join("platform-tools.zip");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {e}"))?;

    let response = client
        .get(platform_url())
        .send()
        .await
        .map_err(|e| format!("Failed to download platform-tools: {e}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "Download failed with status: {}",
            response.status()
        ));
    }

    let total = response.content_length();
    let mut stream = response.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut zip_file =
        std::fs::File::create(&zip_path).map_err(|e| format!("Failed to create zip file: {e}"))?;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Download stream error: {e}"))?;
        std::io::copy(&mut chunk.as_ref(), &mut zip_file)
            .map_err(|e| format!("Failed to write zip chunk: {e}"))?;
        downloaded += chunk.len() as u64;
        on_progress(downloaded, total);
    }
    drop(zip_file);

    // Extract into install_dir; the archive contains a `platform-tools/` folder.
    let extract_result = extract_zip(&zip_path, &install_dir);

    // Always clean up the zip file, even if extraction failed.
    let _ = std::fs::remove_file(&zip_path);

    extract_result?;

    let adb_path = install_dir.join("platform-tools").join(adb_binary_name());
    if !adb_path.exists() {
        return Err(format!(
            "ADB binary not found after extraction: {}",
            adb_path.display()
        ));
    }

    Ok(adb_path)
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
            continue; // Skip symlinks to prevent path traversal.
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

/// Return the path where ADB is expected after a successful download.
pub fn expected_adb_path() -> Option<PathBuf> {
    default_install_dir().map(|d| d.join("platform-tools").join(adb_binary_name()))
}
