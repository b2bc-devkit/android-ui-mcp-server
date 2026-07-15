// Zip extraction with progress reporting.
//
// Extracts the app-package.zip (either from Tauri resources for offline
// installer, or downloaded for online installer) to the user-chosen
// install path. Reports progress via Tauri events.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io;
use std::path::Path;
use tauri::{Emitter, Window};
use zip::ZipArchive;

#[derive(Clone, Serialize, Deserialize)]
pub struct ProgressPayload {
    pub phase: String,
    pub percent: u64,
    pub message: String,
    pub error: bool,
}

/// Emit a progress event to the frontend.
fn emit_progress(window: &Window, phase: &str, percent: u64, message: &str, error: bool) {
    let payload = ProgressPayload {
        phase: phase.to_string(),
        percent,
        message: message.to_string(),
        error,
    };
    let _ = window.emit("install-progress", &payload);
}

/// Extract a zip archive to the target directory.
/// Reports progress as percentage of files extracted.
pub fn extract_zip(zip_path: &Path, dest_dir: &Path, window: &Window) -> Result<(), String> {
    log::info!(
        "Extracting {} to {}",
        zip_path.display(),
        dest_dir.display()
    );

    let file = File::open(zip_path).map_err(|e| format!("Failed to open zip: {e}"))?;

    let mut archive =
        ZipArchive::new(file).map_err(|e| format!("Failed to read zip archive: {e}"))?;

    let total_files = archive.len();
    log::info!("Archive contains {total_files} files");
    if total_files == 0 {
        return Err("The app package zip is empty.".to_string());
    }

    // Create destination directory
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed to create install directory: {e}"))?;

    emit_progress(
        window,
        "extracting",
        0,
        "Extracting application files...",
        false,
    );

    let mut extracted = 0u64;
    let mut last_percent = 0u64;

    for i in 0..total_files {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed to read zip entry {i}: {e}"))?;

        let outpath = match entry.enclosed_name() {
            Some(path) => dest_dir.join(path),
            None => continue, // Skip unsafe paths
        };

        // Skip symlinks to prevent path traversal / arbitrary file writes.
        if entry.is_symlink() {
            log::warn!("Skipping symlink entry: {:?}", entry.name());
            continue;
        }

        if entry.is_dir() {
            std::fs::create_dir_all(&outpath)
                .map_err(|e| format!("Failed to create dir {}: {}", outpath.display(), e))?;
        } else {
            // Create parent directory if needed
            if let Some(parent) = outpath.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create parent dir: {e}"))?;
            }

            let mut outfile = File::create(&outpath)
                .map_err(|e| format!("Failed to create file {}: {}", outpath.display(), e))?;

            // Copy file content
            io::copy(&mut entry, &mut outfile)
                .map_err(|e| format!("Failed to extract {}: {}", outpath.display(), e))?;
        }

        extracted += 1;
        let percent = (extracted * 100) / total_files as u64;

        // Only emit when percent changes (avoid flooding the event loop)
        if percent != last_percent {
            last_percent = percent;
            emit_progress(
                window,
                "extracting",
                percent,
                &format!("Extracting application files... {percent}%"),
                false,
            );
        }
    }

    emit_progress(
        window,
        "extracting",
        100,
        "Application files extracted.",
        false,
    );
    log::info!("Extraction complete: {extracted} files");

    Ok(())
}

/// Get the path to the bundled app-package.zip.
/// For the offline installer, the zip is embedded via include_bytes! and
/// extracted to a temp file at runtime.
/// For the online installer, the zip is downloaded to a temp file.
pub fn get_bundled_zip_path() -> Option<PathBuf> {
    #[cfg(feature = "offline")]
    {
        // The zip is embedded at compile time via include_bytes!.
        // We extract it to a temp file so the zip crate can stream it.
        let temp_zip = std::env::temp_dir().join(format!(
            "android-mcp-app-package-bundled-{}.zip",
            std::process::id()
        ));
        match std::fs::write(&temp_zip, BUNDLED_ZIP) {
            Ok(()) => {
                log::info!("Extracted bundled zip to temp: {}", temp_zip.display());
                Some(temp_zip)
            }
            Err(e) => {
                log::error!("Failed to write bundled zip to temp: {e}");
                None
            }
        }
    }
    #[cfg(not(feature = "offline"))]
    {
        // Online installer — no bundled zip
        None
    }
}

use std::path::PathBuf;

// Embedded app-package.zip for the offline installer.
// The path is relative to the installer/src-tauri/ directory.
#[cfg(feature = "offline")]
const BUNDLED_ZIP: &[u8] = include_bytes!("../resources/app-package.zip");
