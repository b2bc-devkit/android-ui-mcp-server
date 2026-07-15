// Download module — for the online installer variant.
//
// Downloads app-package.zip from GitHub Releases and verifies its SHA256
// hash. The expected hash can be embedded at build time by setting the
// `EXPECTED_SHA256` environment variable before running `cargo build`:
//
//     EXPECTED_SHA256=<hex-hash> cargo build --release --features online
//
// If the env var is not set at build time, the hash is computed and logged
// but not enforced (useful during development).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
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

/// Expected SHA256 hash of the downloaded zip, embedded at build time.
/// Set the `EXPECTED_SHA256` env var before building to enable verification.
const EXPECTED_SHA256: Option<&str> = option_env!("EXPECTED_SHA256");

/// Download the app package zip to the specified path.
/// Reports progress via Tauri events.
/// If `EXPECTED_SHA256` was set at build time, verifies the download hash.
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
        let hasher = download_stream(&mut stream, &mut file, total_size, dest, window).await?;

        drop(file);
        verify_hash(hasher, dest, window)
    })
}

/// Stream download chunks to file, computing SHA256 hash incrementally.
/// Returns the hasher for later verification.
async fn download_stream(
    stream: &mut futures_util::stream::BoxStream<'_, Result<bytes::Bytes, reqwest::Error>>,
    file: &mut File,
    total_size: u64,
    dest: &Path,
    window: &Window,
) -> Result<Sha256, String> {
    use futures_util::StreamExt;

    let mut downloaded: u64 = 0;
    let mut last_percent: u64 = 0;
    let mut hasher = Sha256::new();

    while let Some(chunk_result) = stream.next().await {
        let chunk = chunk_result.map_err(|e| {
            let _ = std::fs::remove_file(dest);
            format!("Download error: {}", e)
        })?;

        hasher.update(&chunk);
        file.write_all(&chunk).map_err(|e| {
            let _ = std::fs::remove_file(dest);
            format!("Write error: {}", e)
        })?;

        downloaded += chunk.len() as u64;

        if total_size > 0 {
            let percent = (downloaded * 100) / total_size;
            if percent != last_percent {
                last_percent = percent;
                let _ = window.emit(
                    "install-progress",
                    &ProgressPayload {
                        phase: "downloading".to_string(),
                        percent,
                        message: format!(
                            "Downloading... {}% ({} MB / {} MB)",
                            percent,
                            downloaded / (1024 * 1024),
                            total_size / (1024 * 1024)
                        ),
                        error: false,
                    },
                );
            }
        }
    }

    log::info!("Download complete: {} bytes", downloaded);
    Ok(hasher)
}

/// Verify the SHA256 hash of the downloaded file.
fn verify_hash(hasher: Sha256, dest: &Path, window: &Window) -> Result<(), String> {
    let computed_hash = hex::encode(hasher.finalize());
    log::info!("Downloaded file SHA256: {computed_hash}");

    if let Some(expected) = EXPECTED_SHA256 {
        if !expected.eq_ignore_ascii_case(&computed_hash) {
            let msg = format!(
                "SHA256 hash mismatch: expected {expected}, got {computed_hash}. \
                 The downloaded file may be corrupted or tampered with."
            );
            log::error!("{msg}");
            let _ = std::fs::remove_file(dest);
            let _ = window.emit(
                "install-progress",
                &ProgressPayload {
                    phase: "downloading".to_string(),
                    percent: 100,
                    message: msg.clone(),
                    error: true,
                },
            );
            return Err(msg);
        }
        log::info!("SHA256 hash verified successfully");
    } else {
        log::warn!(
            "EXPECTED_SHA256 not set at build time; hash verification skipped. \
             Computed hash: {computed_hash}"
        );
    }

    Ok(())
}

/// Compute the SHA256 hash of a file on disk.
/// Useful for generating the expected hash during the build/release process.
#[allow(dead_code)]
pub fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Failed to open file: {}", e))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 8192];
    loop {
        let n = file
            .read(&mut buffer)
            .map_err(|e| format!("Failed to read file: {}", e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}
