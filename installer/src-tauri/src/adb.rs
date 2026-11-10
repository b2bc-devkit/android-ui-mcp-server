//! ADB platform-tools detection and downloader for the installer.
//!
//! Checks whether `adb` is available on the system PATH. If not, downloads
//! the official Google platform-tools archive for the current platform,
//! extracts it to a persistent directory, and returns the path to the
//! `adb` binary.

use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{Emitter, Runtime, Window};

#[cfg(target_os = "windows")]
const WINDOWS_URL: &str =
    "https://dl.google.com/android/repository/platform-tools-latest-windows.zip";
#[cfg(target_os = "macos")]
const MACOS_URL: &str = "https://dl.google.com/android/repository/platform-tools-latest-darwin.zip";
#[cfg(all(unix, not(target_os = "macos")))]
const LINUX_URL: &str = "https://dl.google.com/android/repository/platform-tools-latest-linux.zip";

// `#[cfg]`-gated definitions (rather than `cfg!` in an `if` chain) keep the
// other platforms' constants out of this platform's binary entirely.
#[cfg(target_os = "windows")]
const fn platform_url() -> &'static str {
    WINDOWS_URL
}
#[cfg(target_os = "macos")]
const fn platform_url() -> &'static str {
    MACOS_URL
}
#[cfg(all(unix, not(target_os = "macos")))]
const fn platform_url() -> &'static str {
    LINUX_URL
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

#[cfg(target_os = "windows")]
const fn adb_binary_name() -> &'static str {
    "adb.exe"
}
#[cfg(not(target_os = "windows"))]
const fn adb_binary_name() -> &'static str {
    "adb"
}

/// Install directory used by `download_adb` — test-overridable so tests
/// never touch the real `~/.android-ui-mcp-server` location.
fn adb_install_dir() -> Option<PathBuf> {
    #[cfg(test)]
    {
        if let Some(dir) = crate::test_support::adb_dir_override() {
            return Some(dir);
        }
    }
    default_install_dir()
}

/// Download URL used by `download_adb` — test-overridable so tests can
/// point at a local HTTP server instead of dl.google.com.
fn adb_download_url() -> String {
    #[cfg(test)]
    {
        if let Some(url) = crate::test_support::adb_url_override() {
            return url;
        }
    }
    platform_url().to_string()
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
pub(crate) fn download_adb<R: Runtime>(window: &Window<R>) -> Result<String, String> {
    use std::io::Read;

    let install_dir = adb_install_dir().ok_or("Could not determine install directory")?;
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
    let client = build_http_client()?;

    let response = client
        .get(adb_download_url())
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
        write_zip_chunk(&mut zip_file, &buf[..n])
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

/// Builds the blocking HTTP client for the platform-tools download.
///
/// `ClientBuilder::build` can only fail on a broken TLS/connector stack,
/// which tests cannot provoke — under `cfg(test)` the failure is injected
/// at the string level and the real build is `expect`ed instead, keeping
/// every compiled region reachable.
fn build_http_client() -> Result<reqwest::blocking::Client, String> {
    #[cfg(test)]
    {
        if crate::test_support::take_http_client_fail() {
            return Err("Failed to create HTTP client: test-injected".to_string());
        }
        Ok(reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(600))
            .build()
            .expect("reqwest client build should not fail under test"))
    }
    #[cfg(not(test))]
    {
        reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(600))
            .build()
            .map_err(|e| format!("Failed to create HTTP client: {e}"))
    }
}

/// Writes one downloaded chunk to the zip file — isolated so tests can
/// inject an I/O failure without filling the disk.
fn write_zip_chunk(file: &mut std::fs::File, buf: &[u8]) -> std::io::Result<()> {
    #[cfg(test)]
    if crate::test_support::take_zip_write_fail() {
        return Err(std::io::Error::other("test-injected zip write failure"));
    }
    std::io::Write::write_all(file, buf)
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
            outpath
                .parent()
                .map(|parent| {
                    std::fs::create_dir_all(parent).map_err(|e| {
                        format!(
                            "Failed to create parent directory {}: {e}",
                            parent.display()
                        )
                    })
                })
                .transpose()?;
            let mut outfile = std::fs::File::create(&outpath)
                .map_err(|e| format!("Failed to create file {}: {e}", outpath.display()))?;
            std::io::copy(&mut entry, &mut outfile)
                .map_err(|e| format!("Failed to extract {}: {e}", outpath.display()))?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{temp_dir, test_lock};
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn mock_window() -> (
        tauri::App<tauri::test::MockRuntime>,
        tauri::Window<tauri::test::MockRuntime>,
    ) {
        let app = crate::test_support::mock_app();
        let window = crate::test_support::mock_window(&app);
        (app, window)
    }

    /// Creates a platform-tools zip containing `platform-tools/adb{,.exe}`.
    fn platform_tools_zip(dir: &Path) -> Vec<u8> {
        let zip_path = dir.join("pt.zip");
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let adb_entry = format!("platform-tools/{}", adb_binary_name());
        zip.start_file(adb_entry.as_str(), options).unwrap();
        zip.write_all(b"fake-adb-binary").unwrap();
        zip.start_file("platform-tools/NOTICE.txt", options)
            .unwrap();
        zip.write_all(b"notice").unwrap();
        zip.finish().unwrap();
        std::fs::read(&zip_path).unwrap()
    }

    #[test]
    fn check_adb_returns_structured_result() {
        let _guard = test_lock();
        let dir = temp_dir("adb-check");
        let _profile = crate::test_support::EnvVar::set("USERPROFILE", dir.path());
        let _home = crate::test_support::EnvVar::set("HOME", dir.path());
        let result = check_adb();
        // `found` depends on the machine; the shape must be consistent.
        assert_eq!(result.found, result.path.is_some());
        let expected = dir
            .path()
            .join(".android-ui-mcp-server")
            .join("adb")
            .join("platform-tools")
            .join(adb_binary_name());
        assert_eq!(
            result.download_path.as_deref(),
            Some(expected.to_string_lossy().as_ref())
        );
    }

    #[test]
    fn install_dir_and_url_overrides() {
        let _guard = test_lock();
        let dir = temp_dir("adb-dir");
        crate::test_support::set_adb_dir(Some(dir.path().to_path_buf()));
        assert_eq!(adb_install_dir(), Some(dir.path().to_path_buf()));
        crate::test_support::set_adb_dir(None);
        // No override → falls back to the real default (USERPROFILE-derived).
        assert_eq!(adb_install_dir(), default_install_dir());

        crate::test_support::set_adb_url(Some("http://127.0.0.1:9/x.zip".to_string()));
        assert_eq!(adb_download_url(), "http://127.0.0.1:9/x.zip");
        crate::test_support::set_adb_url(None);
        assert!(adb_download_url().contains("platform-tools-latest"));
    }

    #[test]
    fn default_install_dir_uses_userprofile() {
        let _guard = test_lock();
        let dir = temp_dir("adb-defdir");
        let _profile = crate::test_support::EnvVar::set("USERPROFILE", dir.path());
        let expected = dir.path().join(".android-ui-mcp-server").join("adb");
        #[cfg(windows)]
        assert_eq!(default_install_dir(), Some(expected));
        #[cfg(not(windows))]
        {
            // Non-Windows reads HOME instead.
            let _home = crate::test_support::EnvVar::set("HOME", dir.path());
            assert_eq!(default_install_dir(), Some(expected));
        }
    }

    /// Points the ADB overrides at `install_dir` + a local server port.
    fn arm_download(
        install_dir: &Path,
        status: &str,
        body: Vec<u8>,
        content_length: Option<u64>,
    ) -> u16 {
        crate::test_support::set_adb_dir(Some(install_dir.to_path_buf()));
        let port = crate::test_support::spawn_http_server(status, &[], body, content_length);
        crate::test_support::set_adb_url(Some(format!("http://127.0.0.1:{port}/pt.zip")));
        port
    }

    fn disarm_download() {
        crate::test_support::set_adb_dir(None);
        crate::test_support::set_adb_url(None);
    }

    #[test]
    fn download_adb_success_end_to_end() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-ok");
        let install_dir = root.path().join("adb-install");
        let zip_bytes = platform_tools_zip(root.path());
        let len = u64::try_from(zip_bytes.len()).unwrap();
        arm_download(&install_dir, "200 OK", zip_bytes, Some(len));

        let (_app, window) = mock_window();
        let result = download_adb(&window).expect("download should succeed");

        let expected = install_dir.join("platform-tools").join(adb_binary_name());
        assert_eq!(result, expected.to_string_lossy());
        assert!(expected.exists());
        // The zip file itself is cleaned up after extraction.
        assert!(!install_dir.join("platform-tools.zip").exists());
        disarm_download();
    }

    #[test]
    fn download_adb_succeeds_without_content_length() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-nolen");
        let install_dir = root.path().join("adb-install");
        let zip_bytes = platform_tools_zip(root.path());
        // No Content-Length → body delimited by Connection: close →
        // `total` stays None and the percent-report block is skipped.
        arm_download(&install_dir, "200 OK", zip_bytes, None);

        let (_app, window) = mock_window();
        let result = download_adb(&window).expect("download should succeed");

        let expected = install_dir.join("platform-tools").join(adb_binary_name());
        assert_eq!(result, expected.to_string_lossy());
        assert!(expected.exists());
        disarm_download();
    }

    #[test]
    fn download_adb_fails_on_http_error() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-404");
        let install_dir = root.path().join("adb-install");
        arm_download(&install_dir, "404 Not Found", b"nope".to_vec(), Some(4));

        let (_app, window) = mock_window();
        let err = download_adb(&window).expect_err("should fail");
        assert!(err.contains("404"), "got: {err}");
        disarm_download();
    }

    #[test]
    fn download_adb_fails_when_host_unreachable() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-refused");
        let install_dir = root.path().join("adb-install");
        crate::test_support::set_adb_dir(Some(install_dir));
        let port = crate::test_support::unused_port();
        crate::test_support::set_adb_url(Some(format!("http://127.0.0.1:{port}/pt.zip")));

        let (_app, window) = mock_window();
        let err = download_adb(&window).expect_err("should fail");
        assert!(
            err.contains("Failed to download platform-tools"),
            "got: {err}"
        );
        disarm_download();
    }

    #[test]
    fn download_adb_fails_when_install_dir_blocked() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-blocked");
        // install_dir path goes through an existing FILE → create_dir_all fails.
        let blocker = root.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let install_dir = blocker.join("adb-install");
        crate::test_support::set_adb_dir(Some(install_dir));
        // URL never reached — dir creation fails first; point anywhere.
        crate::test_support::set_adb_url(Some("http://127.0.0.1:9/x.zip".to_string()));

        let (_app, window) = mock_window();
        let err = download_adb(&window).expect_err("should fail");
        assert!(err.contains("install directory"), "got: {err}");
        disarm_download();
    }

    #[test]
    fn download_adb_fails_when_zip_path_is_dir() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-zipdir");
        let install_dir = root.path().join("adb-install");
        std::fs::create_dir_all(&install_dir).unwrap();
        // platform-tools.zip exists as a DIRECTORY → File::create fails
        // after the (successful) HTTP response.
        std::fs::create_dir_all(install_dir.join("platform-tools.zip")).unwrap();
        let body = b"zip-bytes".to_vec();
        let len = u64::try_from(body.len()).unwrap();
        arm_download(&install_dir, "200 OK", body, Some(len));

        let (_app, window) = mock_window();
        let err = download_adb(&window).expect_err("should fail");
        assert!(err.contains("Failed to create zip file"), "got: {err}");
        disarm_download();
    }

    /// Accepts both the wrapped stream-error message and the bare reqwest
    /// phrasing — factored out so every `||` operand is exercised (the
    /// real download error always satisfies the first operand).
    fn is_download_stream_error(err: &str) -> bool {
        err.contains("Download stream error") || err.contains("stream error")
    }

    #[test]
    fn download_adb_fails_when_stream_breaks() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-cut");
        let install_dir = root.path().join("adb-install");
        // Advertise a huge Content-Length but send a tiny body then close —
        // the blocking reader hits an error mid-download.
        arm_download(&install_dir, "200 OK", b"short".to_vec(), Some(1_000_000));

        let (_app, window) = mock_window();
        let err = download_adb(&window).expect_err("should fail");
        assert!(is_download_stream_error(&err), "got: {err}");
        // Cover both `||` operands: the bare phrasing (left false → right
        // runs) and a complete non-match (both false).
        assert!(is_download_stream_error("stream error"));
        assert!(!is_download_stream_error("connection reset by peer"));
        disarm_download();
    }

    #[test]
    fn download_adb_fails_when_adb_missing_after_extract() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-noadb");
        let install_dir = root.path().join("adb-install");
        // Zip extracts fine but contains no adb binary.
        let zip_path = root.path().join("noadb.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            zip.start_file("platform-tools/NOTICE.txt", options)
                .unwrap();
            zip.write_all(b"notice").unwrap();
            zip.finish().unwrap();
        }
        let zip_bytes = std::fs::read(&zip_path).unwrap();
        let len = u64::try_from(zip_bytes.len()).unwrap();
        arm_download(&install_dir, "200 OK", zip_bytes, Some(len));

        let (_app, window) = mock_window();
        let err = download_adb(&window).expect_err("should fail");
        assert!(err.contains("ADB binary not found"), "got: {err}");
        disarm_download();
    }

    #[test]
    fn extract_zip_extracts_platform_tools() {
        let _guard = test_lock();
        let dir = temp_dir("adb-extract");
        let zip_path = dir.path().join("pt.zip");
        let bytes = platform_tools_zip(dir.path());
        std::fs::write(&zip_path, &bytes).unwrap();
        let dest = dir.path().join("dest");

        extract_zip(&zip_path, &dest).expect("extract should succeed");
        assert!(dest.join("platform-tools").join(adb_binary_name()).exists());
        assert!(dest.join("platform-tools").join("NOTICE.txt").exists());
    }

    #[test]
    fn extract_zip_skips_unsafe_entries() {
        let _guard = test_lock();
        let dir = temp_dir("adb-extract-unsafe");
        let zip_path = dir.path().join("unsafe.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            // Traversal entry → enclosed_name() → None → skipped.
            zip.start_file("../escape.exe", options).unwrap();
            zip.write_all(b"evil").unwrap();
            // Symlink entry → skipped.
            zip.add_symlink("link", "/etc/passwd", options).unwrap();
            zip.start_file("ok.txt", options).unwrap();
            zip.write_all(b"fine").unwrap();
            zip.finish().unwrap();
        }
        let dest = dir.path().join("dest");
        extract_zip(&zip_path, &dest).expect("extract should succeed");
        assert!(dest.join("ok.txt").exists());
        assert!(!dest.join("link").exists());
        let names: Vec<_> = std::fs::read_dir(&dest)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(names, [std::ffi::OsString::from("ok.txt")]);
    }

    #[test]
    fn extract_zip_fails_for_missing_and_invalid() {
        let _guard = test_lock();
        let dir = temp_dir("adb-extract-bad");
        let err = extract_zip(&dir.path().join("nope.zip"), &dir.path().join("d"))
            .expect_err("should fail");
        assert!(err.contains("Failed to open zip file"), "got: {err}");

        let bad = dir.path().join("bad.zip");
        std::fs::write(&bad, b"not a zip....................").unwrap();
        let err = extract_zip(&bad, &dir.path().join("d2")).expect_err("should fail");
        assert!(err.contains("Failed to read zip archive"), "got: {err}");
    }

    #[test]
    fn extract_zip_fails_when_dirs_blocked() {
        let _guard = test_lock();
        let dir = temp_dir("adb-extract-blocked");
        let zip_path = dir.path().join("pkg.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            zip.add_directory("sub/", options).unwrap();
            zip.start_file("sub/file.txt", options).unwrap();
            zip.write_all(b"x").unwrap();
            zip.finish().unwrap();
        }
        // dest goes through an existing FILE → every create_dir_all fails.
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let dest = blocker.join("dest");
        let err = extract_zip(&zip_path, &dest).expect_err("should fail");
        // First entry is the directory → dir creation fails.
        assert!(err.contains("Failed to create directory"), "got: {err}");

        // A zip with only a nested FILE entry → parent dir creation fails.
        let zip_path2 = dir.path().join("pkg2.zip");
        {
            let file = std::fs::File::create(&zip_path2).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            zip.start_file("deep/nested/file.txt", options).unwrap();
            zip.write_all(b"x").unwrap();
            zip.finish().unwrap();
        }
        let err = extract_zip(&zip_path2, &dest).expect_err("should fail");
        assert!(
            err.contains("Failed to create parent directory"),
            "got: {err}"
        );
    }

    #[test]
    fn download_adb_fails_without_install_dir() {
        let _guard = test_lock();
        crate::test_support::set_adb_dir(None);
        // Neither USERPROFILE nor HOME → default_install_dir() → None.
        let _up = crate::test_support::EnvVar::unset("USERPROFILE");
        let _home = crate::test_support::EnvVar::unset("HOME");

        let (_app, window) = mock_window();
        let err = download_adb(&window).expect_err("should fail");
        assert!(err.contains("install directory"), "got: {err}");
    }

    #[test]
    fn download_adb_fails_when_http_client_cannot_build() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-client");
        let install_dir = root.path().join("adb-install");
        crate::test_support::set_adb_dir(Some(install_dir));
        crate::test_support::set_adb_url(Some("http://127.0.0.1:9/x.zip".to_string()));
        crate::test_support::arm_http_client_fail();

        let (_app, window) = mock_window();
        let err = download_adb(&window).expect_err("should fail");
        assert!(err.contains("HTTP client"), "got: {err}");
        disarm_download();
    }

    #[test]
    fn download_adb_fails_when_zip_write_fails() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-writefail");
        let install_dir = root.path().join("adb-install");
        let zip_bytes = platform_tools_zip(root.path());
        let len = u64::try_from(zip_bytes.len()).unwrap();
        arm_download(&install_dir, "200 OK", zip_bytes, Some(len));
        crate::test_support::arm_zip_write_fail();

        let (_app, window) = mock_window();
        let err = download_adb(&window).expect_err("should fail");
        assert!(err.contains("zip chunk"), "got: {err}");
        disarm_download();
    }

    #[test]
    fn download_adb_fails_when_downloaded_zip_is_invalid() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-badzip");
        let install_dir = root.path().join("adb-install");
        // HTTP 200 but the body isn't a zip → extraction fails and the
        // `extract_result?` early-return propagates the error.
        arm_download(
            &install_dir,
            "200 OK",
            b"definitely not a zip file".to_vec(),
            None,
        );

        let (_app, window) = mock_window();
        let err = download_adb(&window).expect_err("should fail");
        assert!(err.contains("zip"), "got: {err}");
        disarm_download();
    }

    /// Smashes the local-file-header signature of the SECOND entry so
    /// `ZipArchive::by_index` fails while earlier entries still extract.
    #[test]
    fn extract_zip_fails_when_entry_header_is_corrupt() {
        let _guard = test_lock();
        let dir = temp_dir("adb-extract-badhdr");
        let zip_path = dir.path().join("corrupt.zip");
        let mut bytes = platform_tools_zip(dir.path());
        let sig: &[u8] = b"PK\x03\x04";
        let positions: Vec<usize> = bytes
            .windows(4)
            .enumerate()
            .filter_map(|(i, w)| (w == sig).then_some(i))
            .collect();
        assert!(positions.len() >= 2, "expected at least two entries");
        let second = positions[1];
        bytes[second..second + 4].copy_from_slice(b"JUNK");
        std::fs::write(&zip_path, &bytes).unwrap();

        let err = extract_zip(&zip_path, &dir.path().join("dest"))
            .expect_err("corrupt entry header should fail");
        assert!(err.contains("zip entry"), "got: {err}");
    }

    /// A zip entry whose output path already exists as a DIRECTORY makes
    /// `File::create` fail.
    #[test]
    fn extract_zip_fails_when_output_path_is_a_directory() {
        let _guard = test_lock();
        let dir = temp_dir("adb-extract-outdir");
        let zip_path = dir.path().join("one.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            zip.start_file("blocked.txt", options).unwrap();
            zip.write_all(b"data").unwrap();
            zip.finish().unwrap();
        }
        let dest = dir.path().join("dest");
        std::fs::create_dir_all(dest.join("blocked.txt")).unwrap();

        let err = extract_zip(&zip_path, &dest).expect_err("should fail");
        assert!(err.contains("Failed to create file"), "got: {err}");
    }

    /// Flipping a byte inside an entry's compressed payload makes the
    /// inflate/CRC check fail while `io::copy` drains the entry.
    #[test]
    fn extract_zip_fails_when_entry_data_is_corrupt() {
        let _guard = test_lock();
        let dir = temp_dir("adb-extract-baddata");
        let zip_path = dir.path().join("corrupt-data.zip");
        let mut bytes = platform_tools_zip(dir.path());
        let sig: &[u8] = b"PK\x03\x04";
        let pos = bytes
            .windows(4)
            .position(|w| w == sig)
            .expect("local file header");
        // Local header: name length @ +26, extra length @ +28 (u16 LE).
        let name_len = usize::from(u16::from_le_bytes([bytes[pos + 26], bytes[pos + 27]]));
        let extra_len = usize::from(u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]));
        let data_start = pos + 30 + name_len + extra_len;
        bytes[data_start + 2] ^= 0xFF;
        std::fs::write(&zip_path, &bytes).unwrap();

        let err = extract_zip(&zip_path, &dir.path().join("dest"))
            .expect_err("corrupt entry data should fail");
        assert!(err.contains("Failed to extract"), "got: {err}");
    }
}
