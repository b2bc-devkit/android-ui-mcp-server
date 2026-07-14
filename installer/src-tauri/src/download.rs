// Download module — for the online installer variant.
//
// Downloads app-package.zip from GitHub Releases.
// TODO: Verify SHA256 hash after download to protect against MITM/tampering.
// The hash should be embedded in the installer binary at build time and
// compared after the download completes.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use tauri::{Emitter, Window};

#[derive(Clone, Serialize, Deserialize)]
struct ProgressPayload {
    phase: String,
    percent: u64,
    message: String,
    error: bool,
}

/// The default download URL for the app package.
/// This should be updated for each release.
const DEFAULT_DOWNLOAD_URL: &str =
    "https://github.com/marcin-uliasz/android-ui-mcp-server/releases/latest/download/app-package.zip";

/// Download the app package zip to the specified path.
/// Reports progress via Tauri events.
pub fn download_app_package(dest: &Path, window: &Window) -> Result<(), String> {
    download_with_progress(DEFAULT_DOWNLOAD_URL, dest, window)
}

/// Download a file with progress reporting.
fn download_with_progress(url: &str, dest: &Path, window: &Window) -> Result<(), String> {
    use futures_util::StreamExt;

    let rt =
        tokio::runtime::Runtime::new().map_err(|e| format!("Failed to create runtime: {}", e))?;

    rt.block_on(async {
        let client = reqwest::Client::builder()
            .user_agent("Android-UI-MCP-Installer/2.0")
            .build()
            .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

        let response = client
            .get(url)
            .send()
            .await
            .map_err(|e| format!("Failed to start download: {}", e))?;

        if !response.status().is_success() {
            return Err(format!("HTTP error: {}", response.status()));
        }

        let total_size = response.content_length().unwrap_or(0);
        log::info!("Downloading {} bytes from {}", total_size, url);

        let mut file = File::create(dest).map_err(|e| format!("Failed to create file: {}", e))?;

        let mut stream = response.bytes_stream();
        let mut downloaded: u64 = 0;
        let mut last_percent: u64 = 0;

        while let Some(chunk_result) = stream.next().await {
            let chunk = chunk_result.map_err(|e| format!("Download error: {}", e))?;

            file.write_all(&chunk)
                .map_err(|e| format!("Write error: {}", e))?;

            downloaded += chunk.len() as u64;

            if total_size > 0 {
                let percent = (downloaded * 100) / total_size;
                if percent != last_percent {
                    last_percent = percent;
                    let payload = ProgressPayload {
                        phase: "downloading".to_string(),
                        percent,
                        message: format!(
                            "Downloading... {}% ({} MB / {} MB)",
                            percent,
                            downloaded / (1024 * 1024),
                            total_size / (1024 * 1024)
                        ),
                        error: false,
                    };
                    let _ = window.emit("install-progress", &payload);
                }
            }
        }

        log::info!("Download complete: {} bytes", downloaded);
        Ok(())
    })
}
