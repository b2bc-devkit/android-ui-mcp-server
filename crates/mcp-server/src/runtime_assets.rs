//! Runtime assets downloaded on first use and cached under
//! `~/.android-mcp-server/` (scrcpy server jar, UiAutomator2 server APKs).

use std::path::{Path, PathBuf};

/// Root directory for downloaded runtime assets: `~/.android-mcp-server/`.
pub fn data_dir() -> PathBuf {
    home_dir().join(".android-mcp-server")
}

fn home_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home);
    }
    if let Some(userprofile) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(userprofile);
    }
    PathBuf::from(".")
}

/// Download `url` to `dest` unless it is already cached.
///
/// The body is written to a PID-suffixed temp file and renamed into place,
/// so concurrent processes never observe a partial file; if another process
/// wins the race, its copy is reused.
pub fn download_cached(dest: &Path, url: &str) -> Result<(), String> {
    if dest.exists() {
        return Ok(());
    }
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Failed to create {}: {e}", dir.display()))?;
    }
    log::info!("Downloading {url} ...");
    let mut tmp_name = dest.as_os_str().to_owned();
    tmp_name.push(format!(".download.{}", std::process::id()));
    let tmp = PathBuf::from(tmp_name);

    let result = (|| -> Result<(), String> {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(300))
            .build()
            .map_err(|e| format!("Failed to create HTTP client: {e}"))?;
        let response = client
            .get(url)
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
        std::fs::rename(&tmp, dest).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("Failed to rename temp file: {e}")
        })
    })();

    match result {
        Ok(()) => {
            log::info!("Cached {}", dest.display());
            Ok(())
        }
        Err(_) if dest.exists() => {
            log::info!("{} cached by concurrent process", dest.display());
            Ok(())
        }
        Err(e) => Err(e),
    }
}
