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

/// SHA-256 of `path` as a lowercase hex string.
fn sha256_hex(path: &Path) -> Result<String, String> {
    use sha2::Digest;
    let bytes =
        std::fs::read(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let digest = sha2::Sha256::digest(&bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    Ok(out)
}

/// Whether `path` exists and — when `expected` is set — matches the given
/// lowercase SHA-256 hex digest.
fn file_matches(path: &Path, expected: Option<&str>) -> bool {
    if !path.exists() {
        return false;
    }
    expected.is_none_or(|expected| {
        sha256_hex(path).is_ok_and(|hash| hash.eq_ignore_ascii_case(expected))
    })
}

/// Download `url` to `dest` unless it is already cached.
///
/// The body is written to a PID-suffixed temp file and renamed into place,
/// so concurrent processes never observe a partial file; if another process
/// wins the race, its copy is reused.
///
/// `expected_sha256` (lowercase hex, as published next to the release
/// asset) is verified against the cached copy and against every fresh
/// download: a corrupt cached copy is re-downloaded once, and a checksum
/// mismatch after download is an error.
///
/// # Errors
///
/// Returns an error if the HTTP request fails, the response status is not
/// successful, the response body cannot be read, any file I/O fails, or the
/// downloaded file's SHA-256 does not match `expected_sha256`.
pub fn download_cached(
    dest: &Path,
    url: &str,
    expected_sha256: Option<&str>,
) -> Result<(), String> {
    if file_matches(dest, expected_sha256) {
        return Ok(());
    }
    if dest.exists() {
        // Present but failed the checksum — drop the corrupt copy before
        // re-downloading.
        log::warn!(
            "Cached {} failed checksum verification — re-downloading",
            dest.display()
        );
        let _ = std::fs::remove_file(dest);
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
        if expected_sha256.is_some() && !file_matches(&tmp, expected_sha256) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Checksum mismatch for {url}"));
        }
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
        Err(_) if file_matches(dest, expected_sha256) => {
            log::info!("{} cached by concurrent process", dest.display());
            Ok(())
        }
        Err(e) => Err(e),
    }
}
