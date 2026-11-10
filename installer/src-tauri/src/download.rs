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
use std::io::Write;
use std::path::Path;
use tauri::{Emitter, Runtime, Window};

#[derive(Clone, Serialize, Deserialize)]
struct ProgressPayload {
    phase: String,
    percent: u64,
    message: String,
    error: bool,
}

/// The default download URL for the app package.
/// Uses the current version tag instead of "latest" to ensure the downloaded
/// zip matches the installer's version. The GitHub owner/repo are centralized
/// in `mcp_common::project_info` to avoid drift across the codebase.
const DEFAULT_DOWNLOAD_URL: &str = concat!(
    "https://github.com/",
    env!("CARGO_PKG_HOMEPAGE"),
    "/releases/download/v",
    env!("CARGO_PKG_VERSION"),
    "/app-package.zip"
);

/// Expected SHA256 hash of the downloaded zip, embedded at build time.
/// Set the `EXPECTED_SHA256` env var before building to enable verification.
const EXPECTED_SHA256: Option<&str> = option_env!("EXPECTED_SHA256");

/// The expected hash — plain constant in production builds.
#[cfg(not(test))]
const fn expected_sha256() -> Option<&'static str> {
    EXPECTED_SHA256
}

/// The expected hash — test-overridable so tests can exercise both the
/// match and mismatch branches of `verify_hash`.
#[cfg(test)]
fn expected_sha256() -> Option<&'static str> {
    match crate::test_support::expected_sha256_override() {
        Some(crate::test_support::Sha256Override::Disabled) => None,
        Some(crate::test_support::Sha256Override::Hash(hash)) => Some(hash),
        None => EXPECTED_SHA256,
    }
}

/// Download URL — test-overridable so tests can hit a local HTTP server
/// instead of GitHub Releases.
fn download_url() -> String {
    #[cfg(test)]
    {
        if let Some(url) = crate::test_support::download_url_override() {
            return url;
        }
    }
    DEFAULT_DOWNLOAD_URL.to_string()
}

/// Download the app package zip to the specified path.
/// Reports progress via Tauri events.
/// If `EXPECTED_SHA256` was set at build time, verifies the download hash.
pub(crate) fn download_app_package<R: Runtime>(
    dest: &Path,
    window: &Window<R>,
) -> Result<(), String> {
    #[cfg(test)]
    if crate::test_support::take_download_noop() {
        // Simulates a download that reported success but left no file —
        // exercises callers' missing-package checks.
        return Ok(());
    }
    let url = download_url();
    download_with_progress(&url, dest, window)
}

/// Download a file with progress reporting.
fn download_with_progress<R: Runtime>(
    url: &str,
    dest: &Path,
    window: &Window<R>,
) -> Result<(), String> {
    let rt =
        tokio::runtime::Runtime::new().map_err(|e| format!("Failed to create runtime: {e}"))?;

    rt.block_on(async {
        use futures_util::StreamExt;

        let client = reqwest::Client::builder()
            .user_agent("Android-UI-MCP-Installer/2.0")
            .build()
            .map_err(|e| format!("Failed to create HTTP client: {e}"))?;

        let response = client
            .get(url)
            .send()
            .await
            .map_err(|e| format!("Failed to start download: {e}"))?;

        if !response.status().is_success() {
            return Err(format!("HTTP error: {}", response.status()));
        }

        let total_size = response.content_length().unwrap_or(0);
        log::info!("Downloading {total_size} bytes from {url}");

        let mut file = File::create(dest).map_err(|e| format!("Failed to create file: {e}"))?;

        let mut stream = response.bytes_stream().boxed();
        let hasher = download_stream(&mut stream, &mut file, total_size, dest, window).await?;

        drop(file);
        verify_hash::<R>(hasher, dest, window)
    })
}

/// Stream download chunks to file, computing SHA256 hash incrementally.
/// Returns the hasher for later verification.
async fn download_stream<R: Runtime>(
    stream: &mut futures_util::stream::BoxStream<'_, Result<bytes::Bytes, reqwest::Error>>,
    file: &mut File,
    total_size: u64,
    dest: &Path,
    window: &Window<R>,
) -> Result<Sha256, String> {
    use futures_util::StreamExt;

    let mut downloaded: u64 = 0;
    let mut last_percent: u64 = 0;
    let mut hasher = Sha256::new();

    while let Some(chunk_result) = stream.next().await {
        let chunk = chunk_result.map_err(|e| {
            let _ = std::fs::remove_file(dest);
            format!("Download error: {e}")
        })?;

        hasher.update(&chunk);
        file.write_all(&chunk).map_err(|e| {
            let _ = std::fs::remove_file(dest);
            format!("Write error: {e}")
        })?;

        downloaded += u64::try_from(chunk.len()).unwrap_or(u64::MAX);

        // `checked_div` yields `None` when `total_size == 0`, matching the
        // previous `total_size > 0` guard.
        if let Some(percent) = (downloaded * 100).checked_div(total_size)
            && percent != last_percent
        {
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

    log::info!("Download complete: {downloaded} bytes");

    // Verify that we received all the bytes the server promised.
    if total_size > 0 && downloaded != total_size {
        let _ = std::fs::remove_file(dest);
        return Err(format!(
            "Download incomplete: received {downloaded} of {total_size} bytes"
        ));
    }

    Ok(hasher)
}

/// Verify the SHA256 hash of the downloaded file.
fn verify_hash<R: Runtime>(hasher: Sha256, dest: &Path, window: &Window<R>) -> Result<(), String> {
    let computed_hash = hex::encode(hasher.finalize());
    log::info!("Downloaded file SHA256: {computed_hash}");

    if let Some(expected) = expected_sha256() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{temp_dir, test_lock};
    use futures_util::StreamExt;
    use sha2::Digest;

    fn mock_window() -> (
        tauri::App<tauri::test::MockRuntime>,
        tauri::Window<tauri::test::MockRuntime>,
    ) {
        let app = crate::test_support::mock_app();
        let window = crate::test_support::mock_window(&app);
        (app, window)
    }

    fn sha256_hex(data: &[u8]) -> String {
        hex::encode(Sha256::digest(data))
    }

    /// Without an override `download_url` returns the real GitHub Releases
    /// URL built from the crate version — no network involved.
    #[test]
    fn download_url_defaults_to_github_releases() {
        let _guard = test_lock();
        crate::test_support::set_download_url(None);
        let url = download_url();
        assert!(url.contains("github.com"), "got: {url}");
        assert!(url.ends_with("/app-package.zip"), "got: {url}");
    }

    #[test]
    fn download_app_package_end_to_end() {
        let _guard = test_lock();
        let root = temp_dir("dl-ok");
        let dest = root.path().join("pkg.zip");
        let body = b"fake-zip-content".to_vec();
        let len = u64::try_from(body.len()).unwrap();
        let port = crate::test_support::spawn_http_server("200 OK", &[], body.clone(), Some(len));
        crate::test_support::set_download_url(Some(format!("http://127.0.0.1:{port}/pkg.zip")));

        let (_app, window) = mock_window();
        download_app_package(&dest, &window).expect("download should succeed");
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        crate::test_support::set_download_url(None);
    }

    #[test]
    fn download_app_package_http_error() {
        let _guard = test_lock();
        let root = temp_dir("dl-404");
        let dest = root.path().join("pkg.zip");
        let port =
            crate::test_support::spawn_http_server("404 Not Found", &[], b"no".to_vec(), Some(2));
        crate::test_support::set_download_url(Some(format!("http://127.0.0.1:{port}/pkg.zip")));

        let (_app, window) = mock_window();
        let err = download_app_package(&dest, &window).expect_err("should fail");
        assert!(err.contains("404"), "got: {err}");
        crate::test_support::set_download_url(None);
    }

    #[test]
    fn download_app_package_connection_refused() {
        let _guard = test_lock();
        let root = temp_dir("dl-refused");
        let dest = root.path().join("pkg.zip");
        let port = crate::test_support::unused_port();
        crate::test_support::set_download_url(Some(format!("http://127.0.0.1:{port}/pkg.zip")));

        let (_app, window) = mock_window();
        let err = download_app_package(&dest, &window).expect_err("should fail");
        assert!(err.contains("Failed to start download"), "got: {err}");
        crate::test_support::set_download_url(None);
    }

    #[test]
    fn download_app_package_fails_when_dest_is_dir() {
        let _guard = test_lock();
        let root = temp_dir("dl-destdir");
        let dest = root.path().join("dest-dir");
        std::fs::create_dir_all(&dest).unwrap();
        let port = crate::test_support::spawn_http_server("200 OK", &[], b"x".to_vec(), Some(1));
        crate::test_support::set_download_url(Some(format!("http://127.0.0.1:{port}/pkg.zip")));

        let (_app, window) = mock_window();
        let err = download_app_package(&dest, &window).expect_err("should fail");
        assert!(err.contains("Failed to create file"), "got: {err}");
        crate::test_support::set_download_url(None);
    }

    #[test]
    fn download_app_package_stream_error_on_early_close() {
        let _guard = test_lock();
        let root = temp_dir("dl-early");
        let dest = root.path().join("pkg.zip");
        // Advertise 1MB but send 5 bytes and close → stream error mid-download.
        let port = crate::test_support::spawn_http_server(
            "200 OK",
            &[],
            b"short".to_vec(),
            Some(1_000_000),
        );
        crate::test_support::set_download_url(Some(format!("http://127.0.0.1:{port}/pkg.zip")));

        let (_app, window) = mock_window();
        let err = download_app_package(&dest, &window).expect_err("should fail");
        assert!(err.contains("Download error"), "got: {err}");
        crate::test_support::set_download_url(None);
    }

    #[test]
    fn verify_hash_match_and_mismatch() {
        let _guard = test_lock();
        let root = temp_dir("dl-hash");
        let dest = root.path().join("pkg.zip");
        let (_app, window) = mock_window();
        let data = b"payload";
        let mut hasher = Sha256::new();
        hasher.update(data);

        // Matching expected hash → Ok.
        let expected = sha256_hex(data);
        crate::test_support::set_expected_sha256(Some(crate::test_support::Sha256Override::Hash(
            Box::leak(expected.into_boxed_str()),
        )));
        std::fs::write(&dest, data).unwrap();
        verify_hash(hasher.clone(), &dest, &window).expect("hash should verify");
        assert!(dest.exists());

        // Mismatched expected hash → Err + file removed.
        let mut hasher2 = Sha256::new();
        hasher2.update(data);
        crate::test_support::set_expected_sha256(Some(crate::test_support::Sha256Override::Hash(
            "0000000000000000000000000000000000000000000000000000000000000000",
        )));
        let err = verify_hash(hasher2, &dest, &window).expect_err("should fail");
        assert!(err.contains("SHA256 hash mismatch"), "got: {err}");
        assert!(!dest.exists(), "mismatched file should be removed");

        // No expected hash → warn arm → Ok.
        let mut hasher3 = Sha256::new();
        hasher3.update(data);
        crate::test_support::set_expected_sha256(Some(
            crate::test_support::Sha256Override::Disabled,
        ));
        std::fs::write(&dest, data).unwrap();
        verify_hash(hasher3, &dest, &window).expect("should succeed without expected hash");
    }

    #[test]
    fn download_stream_progress_and_incomplete() {
        let _guard = test_lock();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let root = temp_dir("dl-stream");
        let (_app, window) = mock_window();

        rt.block_on(async {
            // Multiple chunks crossing percent boundaries → progress emits.
            let chunks: Vec<Result<bytes::Bytes, reqwest::Error>> = (0u8..10)
                .map(|i| Ok(bytes::Bytes::from(vec![i; 10])))
                .collect();
            let mut stream = futures_util::stream::iter(chunks).boxed();
            let dest = root.path().join("full.bin");
            let file = File::create(&dest).unwrap();
            let mut file = file;
            let hasher = download_stream(&mut stream, &mut file, 100, &dest, &window)
                .await
                .expect("stream should succeed");
            drop(file);
            assert_eq!(std::fs::read(&dest).unwrap().len(), 100);
            let _ = hasher;

            // Fewer bytes than advertised → "Download incomplete".
            let chunks: Vec<Result<bytes::Bytes, reqwest::Error>> =
                vec![Ok(bytes::Bytes::from_static(b"abc"))];
            let mut stream = futures_util::stream::iter(chunks).boxed();
            let dest2 = root.path().join("short.bin");
            let mut file2 = File::create(&dest2).unwrap();
            let err = download_stream(&mut stream, &mut file2, 100, &dest2, &window)
                .await
                .expect_err("should fail");
            assert!(err.contains("Download incomplete"), "got: {err}");
            assert!(!dest2.exists(), "incomplete file should be removed");

            // total_size == 0 → progress/incomplete checks skipped → Ok.
            let chunks: Vec<Result<bytes::Bytes, reqwest::Error>> =
                vec![Ok(bytes::Bytes::from_static(b"xy"))];
            let mut stream = futures_util::stream::iter(chunks).boxed();
            let dest3 = root.path().join("unknown.bin");
            let mut file3 = File::create(&dest3).unwrap();
            download_stream(&mut stream, &mut file3, 0, &dest3, &window)
                .await
                .expect("should succeed");
        });
    }

    #[test]
    fn download_stream_write_error() {
        let _guard = test_lock();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let root = temp_dir("dl-writeerr");
        let (_app, window) = mock_window();

        rt.block_on(async {
            // Read-only file → write_all fails.
            let dest = root.path().join("ro.bin");
            std::fs::write(&dest, b"x").unwrap();
            let mut perms = std::fs::metadata(&dest).unwrap().permissions();
            perms.set_readonly(true);
            std::fs::set_permissions(&dest, perms).unwrap();
            let mut file = File::open(&dest).unwrap(); // read-only handle
            let chunks: Vec<Result<bytes::Bytes, reqwest::Error>> =
                vec![Ok(bytes::Bytes::from_static(b"data"))];
            let mut stream = futures_util::stream::iter(chunks).boxed();
            let err = download_stream(&mut stream, &mut file, 0, &dest, &window)
                .await
                .expect_err("should fail");
            assert!(err.contains("Write error"), "got: {err}");
            assert!(!dest.exists(), "failed download should remove dest");
        });
    }

    #[test]
    fn download_stream_chunk_error() {
        let _guard = test_lock();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let root = temp_dir("dl-chunkerr");
        let (_app, window) = mock_window();

        rt.block_on(async {
            // Obtain a real reqwest::Error from a refused connection.
            let err = reqwest::get("http://127.0.0.1:1/")
                .await
                .expect_err("connection should fail");
            let chunks: Vec<Result<bytes::Bytes, reqwest::Error>> =
                vec![Ok(bytes::Bytes::from_static(b"ok")), Err(err)];
            let mut stream = futures_util::stream::iter(chunks).boxed();
            let dest = root.path().join("chunk.bin");
            let mut file = File::create(&dest).unwrap();
            let result = download_stream(&mut stream, &mut file, 0, &dest, &window).await;
            assert!(result.is_err(), "stream error should propagate");
            drop(file);
            assert!(!dest.exists(), "failed download should remove dest");
        });
    }
}
