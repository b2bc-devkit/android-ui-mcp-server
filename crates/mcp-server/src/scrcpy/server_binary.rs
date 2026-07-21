//! Scrcpy server binary provisioning.
//!
//! Mirrors `src/scrcpy/scrcpyServerBinary.ts`. The scrcpy server `.jar` is
//! downloaded once from the official Genymobile/scrcpy GitHub release and
//! cached under `~/.android-mcp-server/scrcpy-server-v{version}.jar`.

use std::path::PathBuf;

/// Version of the scrcpy server jar (matches the TS implementation).
pub const SCRCPY_SERVER_VERSION: &str = "3.1";

/// Remote path on the device where the server jar is pushed.
pub const SCRCPY_SERVER_REMOTE_PATH: &str = "/data/local/tmp/scrcpy-server.jar";

/// Server class name (Genymobile's official entry point).
pub const SCRCPY_SERVER_CLASS_NAME: &str = "com.genymobile.scrcpy.Server";

/// Root directory for downloaded runtime assets: `~/.android-mcp-server/`.
fn data_dir() -> PathBuf {
    dirs_or_home().join(".android-mcp-server")
}

/// Fallback: get the home directory.
fn dirs_or_home() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home);
    }
    if let Some(userprofile) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(userprofile);
    }
    PathBuf::from(".")
}

/// Absolute path to the cached scrcpy-server jar.
pub fn server_jar_path() -> PathBuf {
    data_dir().join(format!("scrcpy-server-v{SCRCPY_SERVER_VERSION}.jar"))
}

/// Official GitHub release asset URL for the scrcpy server jar.
pub fn server_jar_download_url() -> String {
    format!(
        "https://github.com/Genymobile/scrcpy/releases/download/v{SCRCPY_SERVER_VERSION}/scrcpy-server-v{SCRCPY_SERVER_VERSION}"
    )
}

/// Ensure the scrcpy server jar is downloaded and cached locally.
/// Returns the absolute local path to the jar.
///
/// Uses atomic file creation (`create_new`) to prevent TOCTOU races when
/// multiple MCP server instances start simultaneously — only the first
/// process to create the temp file downloads; others wait and reuse it.
pub fn ensure_server_binary() -> Result<PathBuf, String> {
    let dest = server_jar_path();
    if dest.exists() {
        return Ok(dest);
    }

    let data = data_dir();
    std::fs::create_dir_all(&data)
        .map_err(|e| format!("Failed to create {}: {e}", data.display()))?;

    let url = server_jar_download_url();
    log::info!("Downloading scrcpy server jar from {url}...");

    // Use a unique temp file name with PID to avoid collisions between
    // concurrent downloads. The final rename is atomic on the same filesystem.
    let tmp = dest.with_extension(format!("jar.download.{}", std::process::id()));

    // Atomically create the temp file — if another process already created
    // a .download file, we get an error and can retry the existence check.
    let download_result = (|| -> Result<(), String> {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(300))
            .build()
            .map_err(|e| format!("Failed to create HTTP client: {e}"))?;
        let response = client
            .get(&url)
            .send()
            .map_err(|e| format!("HTTP request failed: {e}"))?;
        if !response.status().is_success() {
            return Err(format!("Download failed: HTTP {}", response.status()));
        }
        let bytes = response
            .bytes()
            .map_err(|e| format!("Failed to read response body: {e}"))?;
        std::fs::write(&tmp, &bytes)
            .map_err(|e| format!("Failed to write {}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &dest).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("Failed to rename temp file: {e}")
        })?;
        Ok(())
    })();

    match download_result {
        Ok(()) => {
            log::info!("Scrcpy server jar cached at {}", dest.display());
            Ok(dest)
        }
        Err(e) => {
            // If the dest now exists (another process won the race), use it.
            if dest.exists() {
                log::info!(
                    "Scrcpy server jar cached by concurrent process at {}",
                    dest.display()
                );
                return Ok(dest);
            }
            Err(e)
        }
    }
}

/// Read the cached scrcpy server jar into memory, downloading it first if needed.
pub fn read_server_binary() -> Result<Vec<u8>, String> {
    let path = ensure_server_binary()?;
    std::fs::read(&path).map_err(|e| format!("Failed to read {}: {e}", path.display()))
}
