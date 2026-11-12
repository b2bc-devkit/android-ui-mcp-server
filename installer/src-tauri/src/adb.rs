//! ADB detection and installation for the installer.
//!
//! Detection goes beyond `which` because GUI apps on macOS inherit a minimal
//! launchd `PATH` (`/usr/bin:/bin:/usr/sbin:/sbin`) that hides `adb` in
//! Homebrew prefixes and SDK `platform-tools` directories. Candidates:
//! `PATH`, `ANDROID_HOME`/`ANDROID_SDK_ROOT`, a previous installer download,
//! and platform well-known locations (Homebrew prefixes, WinGet Links,
//! Android SDK dirs).
//!
//! Installation prefers the platform's native package manager — Homebrew on
//! macOS, winget on Windows, the distro manager via `pkexec` on Linux — and
//! falls back to downloading the official Google platform-tools archive.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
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

/// Install directory used by `download_platform_tools` — test-overridable
/// so tests never touch the real `~/.android-ui-mcp-server` location.
fn adb_install_dir() -> Option<PathBuf> {
    #[cfg(test)]
    {
        if let Some(dir) = crate::test_support::adb_dir_override() {
            return Some(dir);
        }
    }
    default_install_dir()
}

/// Download URL used by `download_platform_tools` — test-overridable so
/// tests can point at a local HTTP server instead of dl.google.com.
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
    /// Whether `adb` was found on the system PATH or a known location.
    pub(crate) found: bool,
    /// Resolved path to the `adb` binary (if found).
    pub(crate) path: Option<String>,
    /// Path where ADB would be installed if downloaded.
    pub(crate) download_path: Option<String>,
    /// Package manager `install_adb` will use (None → direct download).
    pub(crate) install_method: Option<String>,
}

/// Candidate `adb` locations beyond `PATH`, in priority order: previous
/// installer download, SDK env vars, then platform well-known locations.
fn adb_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = adb_install_dir() {
        candidates.push(dir.join("platform-tools").join(adb_binary_name()));
    }
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(root) = std::env::var_os(var) {
            candidates.push(
                PathBuf::from(root)
                    .join("platform-tools")
                    .join(adb_binary_name()),
            );
        }
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from));
    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from("/opt/homebrew/bin/adb"));
        candidates.push(PathBuf::from("/usr/local/bin/adb"));
        if let Some(home) = &home {
            candidates.push(home.join("Library/Android/sdk/platform-tools/adb"));
            candidates.push(home.join("Android/Sdk/platform-tools/adb"));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(home) = &home {
            candidates.push(home.join("Android/Sdk/platform-tools/adb"));
        }
        candidates.push(PathBuf::from("/opt/android-sdk/platform-tools/adb"));
    }
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            candidates.push(local.join("Android/Sdk/platform-tools/adb.exe"));
            candidates.push(local.join("Microsoft/WinGet/Links/adb.exe"));
        }
        candidates.push(PathBuf::from(r"C:\Android\Sdk\platform-tools\adb.exe"));
    }
    candidates
}

/// Locate an `adb` binary: `PATH` first (respects an explicit user setup),
/// then [`adb_candidates`]. Returns `None` when adb is truly absent.
pub(crate) fn find_adb() -> Option<PathBuf> {
    #[cfg(test)]
    match crate::test_support::adb_path_override() {
        Some(crate::test_support::AdbPathOverride::Found(path)) => return Some(path),
        Some(crate::test_support::AdbPathOverride::NotFound) => return None,
        None => {}
    }
    if let Ok(path) = which::which("adb") {
        return Some(path);
    }
    adb_candidates().into_iter().find(|path| path.is_file())
}

/// Check whether `adb` is available on the system.
pub(crate) fn check_adb() -> AdbCheckResult {
    let found = find_adb();
    let path = found.map(|p| p.to_string_lossy().into_owned());
    let download_path = default_install_dir()
        .map(|d| d.join("platform-tools").join(adb_binary_name()))
        .map(|p| p.to_string_lossy().into_owned());
    AdbCheckResult {
        found: path.is_some(),
        path,
        download_path,
        install_method: detect_package_manager().map(|pm| pm.name),
    }
}

/// A package manager that can install platform-tools, already resolved to
/// an executable plus the full install argument list.
struct PmSpec {
    /// Display name shown in the UI ("Homebrew", "winget", "apt", …).
    name: String,
    /// Resolved executable (brew / winget / pkexec).
    program: PathBuf,
    /// Arguments implementing `install platform-tools`.
    args: Vec<String>,
}

/// Detect the platform's native package manager for installing ADB.
///
/// - macOS: `brew install --cask android-platform-tools` — Homebrew is
///   looked up in `PATH` plus `/opt/homebrew/bin` and `/usr/local/bin`,
///   which the minimal launchd `PATH` does not cover.
/// - Windows: `winget install Google.PlatformTools` — resolves via `PATH`
///   or the WindowsApps app-execution-alias directory.
/// - Linux: the first available distro package manager, run through
///   `pkexec` for a graphical elevation prompt. Debian-family systems get
///   `adb || android-tools-adb` (the package was renamed in Debian 12 /
///   Ubuntu 22.10); everything else installs `android-tools`.
///
/// Returns `None` when no usable manager exists — the caller falls back to
/// the platform-tools zip download.
fn detect_package_manager() -> Option<PmSpec> {
    #[cfg(test)]
    match crate::test_support::adb_pm_override() {
        Some(crate::test_support::AdbPmOverride::Disabled) => return None,
        Some(crate::test_support::AdbPmOverride::Command { name, argv }) => {
            let (program, args) = argv.split_first()?;
            return Some(PmSpec {
                name,
                program: PathBuf::from(program),
                args: args.to_vec(),
            });
        }
        None => {}
    }

    #[cfg(target_os = "macos")]
    {
        let brew = which::which("brew").ok().or_else(|| {
            ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
                .iter()
                .map(PathBuf::from)
                .find(|path| path.is_file())
        })?;
        Some(PmSpec {
            name: "Homebrew".to_string(),
            program: brew,
            args: ["install", "--cask", "android-platform-tools"]
                .iter()
                .map(|arg| (*arg).to_string())
                .collect(),
        })
    }
    #[cfg(target_os = "windows")]
    {
        let winget = which::which("winget").ok().or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .map(|dir| dir.join("Microsoft/WindowsApps/winget.exe"))
                .filter(|path| path.is_file())
        })?;
        Some(PmSpec {
            name: "winget".to_string(),
            program: winget,
            args: [
                "install",
                "--id",
                "Google.PlatformTools",
                "-e",
                "--accept-package-agreements",
                "--accept-source-agreements",
                "--disable-interactivity",
            ]
            .iter()
            .map(|arg| (*arg).to_string())
            .collect(),
        })
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let pkexec = which::which("pkexec").ok()?;
        const MANAGERS: [(&str, &str); 6] = [
            ("apt-get", "apt"),
            ("dnf", "dnf"),
            ("yum", "yum"),
            ("pacman", "pacman"),
            ("zypper", "zypper"),
            ("apk", "apk"),
        ];
        for (binary, name) in MANAGERS {
            let Ok(program) = which::which(binary) else {
                continue;
            };
            let args = if binary == "apt-get" {
                vec![
                    "/bin/sh".to_string(),
                    "-c".to_string(),
                    "apt-get install -y adb || apt-get install -y android-tools-adb".to_string(),
                ]
            } else {
                let rest: Vec<&str> = match binary {
                    "dnf" | "yum" => vec!["install", "-y", "android-tools"],
                    "pacman" => vec!["-S", "--noconfirm", "--needed", "android-tools"],
                    "zypper" => vec!["--non-interactive", "install", "android-tools"],
                    _ => vec!["add", "android-tools"],
                };
                std::iter::once(program.to_string_lossy().into_owned())
                    .chain(rest.iter().map(|arg| (*arg).to_string()))
                    .collect()
            };
            return Some(PmSpec {
                name: name.to_string(),
                program: pkexec,
                args,
            });
        }
        None
    }
}

/// Progress event emitted to the frontend during ADB installation.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AdbInstallProgress {
    stage: String,
    percent: u64,
    message: String,
}

fn emit_progress<R: Runtime>(window: &Window<R>, stage: &str, percent: u64, message: String) {
    let _ = window.emit(
        "adb-install-progress",
        AdbInstallProgress {
            stage: stage.to_string(),
            percent,
            message,
        },
    );
}

/// Install ADB for the user. Prefers the platform's native package manager
/// (Homebrew / winget / distro manager via `pkexec`); when none is available
/// or it fails, falls back to downloading the official platform-tools zip.
/// Progress is emitted to the frontend via `adb-install-progress` events.
/// Returns the resolved path to the `adb` binary.
pub(crate) fn install_adb<R: Runtime>(window: &Window<R>) -> Result<String, String> {
    let mut failures: Vec<String> = Vec::new();

    if let Some(pm) = detect_package_manager() {
        emit_progress(
            window,
            "installing",
            0,
            format!("Installing platform-tools via {}...", pm.name),
        );
        match run_package_manager(&pm, window) {
            Err(spawn_error) => failures.push(format!("{}: {spawn_error}", pm.name)),
            Ok(status) => match find_adb() {
                Some(path) => {
                    let path = path.to_string_lossy().into_owned();
                    emit_progress(window, "done", 100, format!("ADB installed to {path}"));
                    return Ok(path);
                }
                None => failures.push(format!(
                    "{}: exited with {status} but adb was not found afterwards",
                    pm.name
                )),
            },
        }
    }

    match download_platform_tools(window) {
        Ok(path) => Ok(path),
        Err(download_error) => {
            failures.push(format!("download: {download_error}"));
            Err(failures.join("; "))
        }
    }
}

/// Runs the package manager command, forwarding each output line to the
/// frontend as an `installing` progress event. Returns the exit status —
/// a non-zero exit is not an error here because a partial success (e.g.
/// "already installed") may still leave a working `adb` behind.
fn run_package_manager<R: Runtime>(pm: &PmSpec, window: &Window<R>) -> Result<ExitStatus, String> {
    use std::io::{BufRead, BufReader};

    let mut child = Command::new(&pm.program)
        .args(&pm.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to launch: {e}"))?;

    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "stderr pipe missing".to_string())?;
    let stderr_window = window.clone();
    let stderr_reader = std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            let line = line.trim();
            if !line.is_empty() {
                emit_progress(&stderr_window, "installing", 0, line.to_string());
            }
        }
    });

    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let line = line.trim();
            if !line.is_empty() {
                emit_progress(window, "installing", 0, line.to_string());
            }
        }
    }
    let _ = stderr_reader.join();
    child.wait().map_err(|e| format!("failed to wait: {e}"))
}

/// Download the official platform-tools zip, extract it, and return the
/// path to the `adb` binary. Used when no package manager is available.
fn download_platform_tools<R: Runtime>(window: &Window<R>) -> Result<String, String> {
    use std::io::Read;

    let install_dir = adb_install_dir().ok_or("Could not determine install directory")?;
    std::fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Failed to create install directory: {e}"))?;

    let zip_path = install_dir.join("platform-tools.zip");

    emit_progress(
        window,
        "downloading",
        0,
        "Downloading platform-tools...".to_string(),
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
                emit_progress(
                    window,
                    "downloading",
                    percent,
                    format!("Downloaded {downloaded} / {t} bytes"),
                );
            }
        }
    }
    drop(zip_file);

    emit_progress(
        window,
        "extracting",
        0,
        "Extracting platform-tools...".to_string(),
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

    emit_progress(
        window,
        "done",
        100,
        format!("ADB installed to {}", adb_path.display()),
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

    /// Points the ADB overrides at `install_dir` + a local server port, and
    /// disables the package-manager path so `install_adb` deterministically
    /// exercises the download fallback on every dev machine.
    fn arm_download(
        install_dir: &Path,
        status: &str,
        body: Vec<u8>,
        content_length: Option<u64>,
    ) -> u16 {
        crate::test_support::set_adb_dir(Some(install_dir.to_path_buf()));
        crate::test_support::set_adb_pm_override(Some(
            crate::test_support::AdbPmOverride::Disabled,
        ));
        crate::test_support::set_adb_path(Some(crate::test_support::AdbPathOverride::NotFound));
        let port = crate::test_support::spawn_http_server(status, &[], body, content_length);
        crate::test_support::set_adb_url(Some(format!("http://127.0.0.1:{port}/pt.zip")));
        port
    }

    fn disarm_download() {
        crate::test_support::set_adb_dir(None);
        crate::test_support::set_adb_url(None);
        crate::test_support::set_adb_pm_override(None);
        crate::test_support::set_adb_path(None);
    }

    #[test]
    fn install_adb_success_end_to_end() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-ok");
        let install_dir = root.path().join("adb-install");
        let zip_bytes = platform_tools_zip(root.path());
        let len = u64::try_from(zip_bytes.len()).unwrap();
        arm_download(&install_dir, "200 OK", zip_bytes, Some(len));

        let (_app, window) = mock_window();
        let result = install_adb(&window).expect("download should succeed");

        let expected = install_dir.join("platform-tools").join(adb_binary_name());
        assert_eq!(result, expected.to_string_lossy());
        assert!(expected.exists());
        // The zip file itself is cleaned up after extraction.
        assert!(!install_dir.join("platform-tools.zip").exists());
        disarm_download();
    }

    #[test]
    fn install_adb_succeeds_without_content_length() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-nolen");
        let install_dir = root.path().join("adb-install");
        let zip_bytes = platform_tools_zip(root.path());
        // No Content-Length → body delimited by Connection: close →
        // `total` stays None and the percent-report block is skipped.
        arm_download(&install_dir, "200 OK", zip_bytes, None);

        let (_app, window) = mock_window();
        let result = install_adb(&window).expect("download should succeed");

        let expected = install_dir.join("platform-tools").join(adb_binary_name());
        assert_eq!(result, expected.to_string_lossy());
        assert!(expected.exists());
        disarm_download();
    }

    #[test]
    fn install_adb_fails_on_http_error() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-404");
        let install_dir = root.path().join("adb-install");
        arm_download(&install_dir, "404 Not Found", b"nope".to_vec(), Some(4));

        let (_app, window) = mock_window();
        let err = install_adb(&window).expect_err("should fail");
        assert!(err.contains("404"), "got: {err}");
        disarm_download();
    }

    #[test]
    fn install_adb_fails_when_host_unreachable() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-refused");
        let install_dir = root.path().join("adb-install");
        crate::test_support::set_adb_dir(Some(install_dir));
        crate::test_support::set_adb_pm_override(Some(
            crate::test_support::AdbPmOverride::Disabled,
        ));
        crate::test_support::set_adb_path(Some(crate::test_support::AdbPathOverride::NotFound));
        let port = crate::test_support::unused_port();
        crate::test_support::set_adb_url(Some(format!("http://127.0.0.1:{port}/pt.zip")));

        let (_app, window) = mock_window();
        let err = install_adb(&window).expect_err("should fail");
        assert!(
            err.contains("Failed to download platform-tools"),
            "got: {err}"
        );
        disarm_download();
    }

    #[test]
    fn install_adb_fails_when_install_dir_blocked() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-blocked");
        // install_dir path goes through an existing FILE → create_dir_all fails.
        let blocker = root.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let install_dir = blocker.join("adb-install");
        crate::test_support::set_adb_dir(Some(install_dir));
        crate::test_support::set_adb_pm_override(Some(
            crate::test_support::AdbPmOverride::Disabled,
        ));
        // URL never reached — dir creation fails first; point anywhere.
        crate::test_support::set_adb_url(Some("http://127.0.0.1:9/x.zip".to_string()));

        let (_app, window) = mock_window();
        let err = install_adb(&window).expect_err("should fail");
        assert!(err.contains("install directory"), "got: {err}");
        disarm_download();
    }

    #[test]
    fn install_adb_fails_when_zip_path_is_dir() {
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
        let err = install_adb(&window).expect_err("should fail");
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
    fn install_adb_fails_when_stream_breaks() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-cut");
        let install_dir = root.path().join("adb-install");
        // Advertise a huge Content-Length but send a tiny body then close —
        // the blocking reader hits an error mid-download.
        arm_download(&install_dir, "200 OK", b"short".to_vec(), Some(1_000_000));

        let (_app, window) = mock_window();
        let err = install_adb(&window).expect_err("should fail");
        assert!(is_download_stream_error(&err), "got: {err}");
        // Cover both `||` operands: the bare phrasing (left false → right
        // runs) and a complete non-match (both false).
        assert!(is_download_stream_error("stream error"));
        assert!(!is_download_stream_error("connection reset by peer"));
        disarm_download();
    }

    #[test]
    fn install_adb_fails_when_adb_missing_after_extract() {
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
        let err = install_adb(&window).expect_err("should fail");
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
    fn install_adb_fails_without_install_dir() {
        let _guard = test_lock();
        crate::test_support::set_adb_dir(None);
        crate::test_support::set_adb_pm_override(Some(
            crate::test_support::AdbPmOverride::Disabled,
        ));
        // Neither USERPROFILE nor HOME → default_install_dir() → None.
        let _up = crate::test_support::EnvVar::unset("USERPROFILE");
        let _home = crate::test_support::EnvVar::unset("HOME");

        let (_app, window) = mock_window();
        let err = install_adb(&window).expect_err("should fail");
        assert!(err.contains("install directory"), "got: {err}");
        crate::test_support::set_adb_pm_override(None);
    }

    #[test]
    fn install_adb_fails_when_http_client_cannot_build() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-client");
        let install_dir = root.path().join("adb-install");
        crate::test_support::set_adb_dir(Some(install_dir));
        crate::test_support::set_adb_pm_override(Some(
            crate::test_support::AdbPmOverride::Disabled,
        ));
        crate::test_support::set_adb_url(Some("http://127.0.0.1:9/x.zip".to_string()));
        crate::test_support::arm_http_client_fail();

        let (_app, window) = mock_window();
        let err = install_adb(&window).expect_err("should fail");
        assert!(err.contains("HTTP client"), "got: {err}");
        disarm_download();
    }

    #[test]
    fn install_adb_fails_when_zip_write_fails() {
        let _guard = test_lock();
        let root = temp_dir("adb-dl-writefail");
        let install_dir = root.path().join("adb-install");
        let zip_bytes = platform_tools_zip(root.path());
        let len = u64::try_from(zip_bytes.len()).unwrap();
        arm_download(&install_dir, "200 OK", zip_bytes, Some(len));
        crate::test_support::arm_zip_write_fail();

        let (_app, window) = mock_window();
        let err = install_adb(&window).expect_err("should fail");
        assert!(err.contains("zip chunk"), "got: {err}");
        disarm_download();
    }

    #[test]
    fn install_adb_fails_when_downloaded_zip_is_invalid() {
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
        let err = install_adb(&window).expect_err("should fail");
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

    // ---------- find_adb / package-manager tests ----------

    /// A fake package manager that "installs" adb into `install_dir`'s
    /// platform-tools folder — the download-install location, which
    /// `find_adb` checks before platform well-known paths.
    fn pm_installing_adb(install_dir: &Path) -> crate::test_support::AdbPmOverride {
        let target = install_dir.join("platform-tools");
        let adb = target.join(adb_binary_name());
        #[cfg(unix)]
        let argv = vec![
            "/bin/sh".to_string(),
            "-c".to_string(),
            format!(
                "mkdir -p '{}' && printf adb > '{}'",
                target.display(),
                adb.display()
            ),
        ];
        #[cfg(windows)]
        let argv = vec![
            "cmd".to_string(),
            "/C".to_string(),
            format!(
                "mkdir \"{}\" & echo adb > \"{}\"",
                target.display(),
                adb.display()
            ),
        ];
        crate::test_support::AdbPmOverride::Command {
            name: "fake-pm".to_string(),
            argv,
        }
    }

    /// A fake package manager that runs, prints output and exits with
    /// `code` without producing an adb binary.
    fn noop_pm(code: i32) -> crate::test_support::AdbPmOverride {
        #[cfg(unix)]
        let argv = vec![
            "/bin/sh".to_string(),
            "-c".to_string(),
            format!("echo 'reading package lists'; exit {code}"),
        ];
        #[cfg(windows)]
        let argv = vec![
            "cmd".to_string(),
            "/C".to_string(),
            format!("echo reading package lists & exit {code}"),
        ];
        crate::test_support::AdbPmOverride::Command {
            name: "fake-pm".to_string(),
            argv,
        }
    }

    #[test]
    fn find_adb_honors_override() {
        let _guard = test_lock();
        let fake = PathBuf::from("/somewhere/adb");
        crate::test_support::set_adb_path(Some(crate::test_support::AdbPathOverride::Found(
            fake.clone(),
        )));
        assert_eq!(find_adb(), Some(fake));
        crate::test_support::set_adb_path(Some(crate::test_support::AdbPathOverride::NotFound));
        assert_eq!(find_adb(), None);
        crate::test_support::set_adb_path(None);
    }

    #[test]
    fn adb_candidates_prefers_install_dir_then_sdk_env() {
        let _guard = test_lock();
        let dir = temp_dir("adb-cand");
        crate::test_support::set_adb_dir(Some(dir.path().to_path_buf()));
        let sdk = temp_dir("adb-cand-sdk");
        let _env = crate::test_support::EnvVar::set("ANDROID_HOME", sdk.path());

        let candidates = adb_candidates();
        assert_eq!(
            candidates[0],
            dir.path().join("platform-tools").join(adb_binary_name())
        );
        assert_eq!(
            candidates[1],
            sdk.path().join("platform-tools").join(adb_binary_name())
        );

        crate::test_support::set_adb_dir(None);
    }

    #[test]
    fn check_adb_reports_install_method() {
        let _guard = test_lock();
        crate::test_support::set_adb_pm_override(Some(
            crate::test_support::AdbPmOverride::Disabled,
        ));
        assert_eq!(check_adb().install_method, None);

        crate::test_support::set_adb_pm_override(Some(noop_pm(0)));
        assert_eq!(check_adb().install_method.as_deref(), Some("fake-pm"));
        crate::test_support::set_adb_pm_override(None);
    }

    #[test]
    fn package_manager_override_builds_spec() {
        let _guard = test_lock();
        crate::test_support::set_adb_pm_override(Some(noop_pm(0)));
        let pm = detect_package_manager().expect("fake pm expected");
        assert_eq!(pm.name, "fake-pm");
        assert!(pm.program.is_absolute());
        assert_eq!(pm.args.len(), 2);

        crate::test_support::set_adb_pm_override(Some(
            crate::test_support::AdbPmOverride::Disabled,
        ));
        assert!(detect_package_manager().is_none());

        // An empty argv is a broken override → treated as "no pm".
        crate::test_support::set_adb_pm_override(Some(
            crate::test_support::AdbPmOverride::Command {
                name: "empty".to_string(),
                argv: vec![],
            },
        ));
        assert!(detect_package_manager().is_none());
        crate::test_support::set_adb_pm_override(None);
    }

    #[test]
    fn install_adb_via_package_manager() {
        let _guard = test_lock();
        let root = temp_dir("adb-pm");
        let install_dir = root.path().join("adb-install");
        crate::test_support::set_adb_dir(Some(install_dir.clone()));
        crate::test_support::set_adb_pm_override(Some(pm_installing_adb(&install_dir)));

        // Force find_adb's result for machine independence; the pm script
        // must still produce the file for the assertion below.
        let expected = install_dir.join("platform-tools").join(adb_binary_name());
        crate::test_support::set_adb_path(Some(crate::test_support::AdbPathOverride::Found(
            expected.clone(),
        )));

        let (_app, window) = mock_window();
        let result = install_adb(&window).expect("pm install should succeed");
        assert_eq!(result, expected.to_string_lossy());
        assert!(expected.is_file(), "fake pm did not create {expected:?}");
        disarm_download();
    }

    #[test]
    fn install_adb_falls_back_to_download_when_pm_finds_nothing() {
        let _guard = test_lock();
        let root = temp_dir("adb-pm-fallback");
        let install_dir = root.path().join("adb-install");
        let zip_bytes = platform_tools_zip(root.path());
        let len = u64::try_from(zip_bytes.len()).unwrap();
        arm_download(&install_dir, "200 OK", zip_bytes, Some(len));
        // PM runs and exits cleanly, but adb stays undetected → fallback.
        crate::test_support::set_adb_pm_override(Some(noop_pm(0)));

        let (_app, window) = mock_window();
        let result = install_adb(&window).expect("download fallback should succeed");
        let expected = install_dir.join("platform-tools").join(adb_binary_name());
        assert_eq!(result, expected.to_string_lossy());
        disarm_download();
    }

    #[test]
    fn install_adb_falls_back_to_download_when_pm_cannot_launch() {
        let _guard = test_lock();
        let root = temp_dir("adb-pm-spawn");
        let install_dir = root.path().join("adb-install");
        let zip_bytes = platform_tools_zip(root.path());
        let len = u64::try_from(zip_bytes.len()).unwrap();
        arm_download(&install_dir, "200 OK", zip_bytes, Some(len));
        crate::test_support::set_adb_pm_override(Some(
            crate::test_support::AdbPmOverride::Command {
                name: "missing-pm".to_string(),
                argv: vec!["./definitely-not-a-real-package-manager".to_string()],
            },
        ));

        let (_app, window) = mock_window();
        let result = install_adb(&window).expect("download fallback should succeed");
        let expected = install_dir.join("platform-tools").join(adb_binary_name());
        assert_eq!(result, expected.to_string_lossy());
        disarm_download();
    }

    #[test]
    fn install_adb_reports_pm_and_download_failures() {
        let _guard = test_lock();
        let root = temp_dir("adb-pm-both-fail");
        let install_dir = root.path().join("adb-install");
        arm_download(&install_dir, "404 Not Found", b"nope".to_vec(), Some(4));
        crate::test_support::set_adb_pm_override(Some(
            crate::test_support::AdbPmOverride::Command {
                name: "missing-pm".to_string(),
                argv: vec!["./definitely-not-a-real-package-manager".to_string()],
            },
        ));

        let (_app, window) = mock_window();
        let err = install_adb(&window).expect_err("should fail");
        assert!(err.contains("missing-pm"), "got: {err}");
        assert!(err.contains("404"), "got: {err}");
        disarm_download();
    }
}
